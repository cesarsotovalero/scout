# Architecture

Scout is one Rust program with a React interface. Its state is one folder with a SQLite file and the raw accounts. It needs
a model server for two things only: to read a thesis, and to turn text into vectors.

## From the register to a longlist

```mermaid
flowchart LR
    register["Company register<br/>who, where, what"] --> sync["scout sync"]
    accounts["Register of accounts"] --> nordfilings["nordfilings<br/>map and check"] --> sync
    sync --> db[("SQLite")]
    files["Swedish files<br/>that you downloaded"] --> sweden["scout sync-sweden"] --> db
    db --> embed["scout embed"] <--> model["Model server<br/>on your computer"]
    embed --> db
    db --> app["app.rs<br/>all companies in memory"]
    deals["deals.csv<br/>past sales"] --> app
    app --> api["HTTP API"] --> web["React interface"]
    app --> cli["Command line"]
    api <-- "a thesis" --> model
```

| Module | Job |
| --- | --- |
| `register.rs` | Downloads the Norwegian companies: name, industry, purpose, place, employees |
| `sweden.rs` | Reads the Swedish companies and their annual reports from downloaded files |
| `universe.rs` | Loads companies and accounts. The only way to the accounts is through a day |
| `sector.rs` | 23 sectors from the industry codes |
| `rank.rs` | The nine measures and the scorecard |
| `backtest.rs` | Past deals, the choice of inputs, the test |
| `model.rs` | Talks to any model server with the HTTP interface of OpenAI |
| `screen.rs` | Reads a thesis into conditions, and checks what the model wrote |
| `vectors.rs` | Makes, stores and compares the vectors |
| `app.rs` | Longlist, similar companies, search. The interface and the command line both ask here |
| `api.rs` | The HTTP API |

Downloading, mapping and checking the accounts is the work of [nordfilings](https://github.com/cesarsotovalero/nordfilings),
which Scout uses as a library. Both keep their tables in the same file.

## Reading a thesis

```mermaid
sequenceDiagram
    actor You
    participant Scout
    participant Model as Model server
    You->>Scout: Installers in Western Norway, sales of 50 to 500 million, profitable, family-owned
    Scout->>Model: the thesis, and the form of the answer
    Model-->>Scout: business, sectors, places, limits with the words behind them, the rest
    Scout->>Scout: keep a limit only if its number is in the thesis
    Scout->>Model: the business, as text
    Model-->>Scout: a vector
    Scout->>Scout: filter, compare the business, rank
    Scout-->>You: conditions to change, longlist, and "check by hand: family-owned"
```

The model never sees a company and never picks one. It fills in a form, and you see and change the form. The same screen
always gives the same longlist.

Language models like to add numbers that sound right. So each limit has to come with the words of the thesis that state it.
Scout looks for the number in these words and in the thesis itself. If either lacks it, the limit is left out and the page
says so. Conditions to check by hand have to be words of the thesis too.

## Decisions

**A scorecard, not a neural network.** There are 29 deals to learn from. A sum of weights can be fitted with so few, it can
be tested, and its reasons are exact.

**The search by business looks twice.** A thesis has a few words, often in English. The companies describe themselves in
whole Norwegian sentences. So Scout first finds the ten companies closest to your words, and then searches again for a mix of
your words and these ten. That finds more than one look, and more than letting the model translate the words. Each country
gets its own second look. With one for both, the ten were all Norwegian, and most of the right Swedish companies were
missing. [The numbers](#tests-with-a-model).

**Vectors are compared one by one.** There are 17,000 of them, and comparing them all takes a few milliseconds. A
vector database would be one more service to run, for no gain.

**Everything is in memory.** The program loads the companies once, in a few seconds. After `scout sync` or
`scout embed`, start it again.

**Open models on your computer.** Which companies an investor looks at is sensitive. By default nothing leaves the computer.

## API

| Request | Answer |
| --- | --- |
| `GET /api/about` | Date of the ranking, measures, sectors, places |
| `POST /api/thesis` `{"text": "…"}` | The screen, what to check by hand, and what was left out |
| `POST /api/longlist` with a screen | Companies that meet it, best ranked first, with reasons |
| `GET /api/companies?q=…` | Companies by part of a name or number |
| `GET /api/companies/{id}` | Accounts and rank of one company |
| `GET /api/companies/{id}/similar?add_ons=true` | Companies that do the same, at most a third as large |
| `GET /api/backtest` | The whole report of the test |

A screen:

```json
{
  "about": "plumbing, heating and ventilation installers",
  "sectors": ["building_services"],
  "places": ["NO-11", "NO-46", "NO-15"],
  "ranges": { "revenue": { "min": 50, "max": 500 }, "margin": { "min": 0 } }
}
```

There are no accounts and no passwords, so the server listens only on your own computer unless you change `SCOUT_LISTEN`.

## Tests

`cargo test` covers the parts that can be wrong without anyone noticing: no accounts from the future, no limit that the thesis
does not state, a scorecard whose reasons add up to the score, shared ranks, and a valid list of deals. No test needs the
network.

### Tests with a model

Two tests need a model server, so they run on request. [CONTRIBUTING.md](../CONTRIBUTING.md#commands) has the commands.

**Reading a thesis.** [`tests/theses.toml`](../tests/theses.toml) has 24 theses in English, Norwegian and Swedish, with the
conditions that a careful reader would set. Ministral 3 3B, the default model, needs 12 seconds for each on four processor
cores without a graphics card:

| Condition | Right in |
| --- | --- |
| Places | 22 of 24 |
| Sectors | 22 of 24 |
| Limits | 22 of 24 |
| Conditions to check by hand | 23 of 24 |
| Places, sectors and limits, all three | 18 of 24 |

No limit was made up. These are the six theses with a mistake: suppliers of equipment to fish farms became the sector
*Farming and seafood*, Norwegian plumbers and electricians became *Construction* and *Repair and personal services*, "in and
around Oslo" became Oslo without Akershus, a thesis in Swedish that names no place became Sweden, and "fast growing" and "is
now negative" did not become limits. A wrong sector makes the longlist short or empty, so look at the conditions before you
use the list.

The test does not check the words for the business. The model sometimes writes some where the thesis names no business, such as
"cash-rich companies". Empty the field then.

**Finding a business.** [`tests/businesses.toml`](../tests/businesses.toml) has 16 kinds of business that have their own
industry code, in a few English words. The search does not see the code, so the code tells if a company found is right:

| | Norway, once | Norway, twice | Sweden, once | Sweden, twice |
| --- | --- | --- | --- | --- |
| Average precision, 1 is best | 0.70 | 0.76 | 0.62 | 0.71 |
| Companies on the list that have the code | 79% | 79% | 70% | 64% |
| Companies with the code that are on the list | 48% | 74% | 27% | 69% |

Norway is all 17,333 companies. For Sweden, the test used 3,470 companies drawn from the whole register: 2,600 at random, and
up to 60 of each of the 16 kinds. The worst are roofers, where the search finds other building trades.

Both sets are small, and the instructions for the model, the ten companies and the limit for the list were chosen by looking at
them. Expect somewhat worse results with your own thesis.
