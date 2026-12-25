<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/logo-dark.svg">
    <img src="docs/images/logo.svg" alt="Scout" height="72">
  </picture>
</p>

<h3 align="center">Write what you would buy, and get a ranked list of private companies that match.</h3>

<p align="center">
  <a href="https://github.com/cesarsotovalero/scout/actions/workflows/ci.yml"><img src="https://github.com/cesarsotovalero/scout/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <img src="https://img.shields.io/badge/companies-17%2C333-5d6a72" alt="17,333 companies">
  <img src="https://img.shields.io/badge/tested%20on-25%20buyouts-d62d20" alt="Tested on 25 buyouts">
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-MIT-5d6a72" alt="MIT licence"></a>
</p>

<p align="center">
  <a href="#from-a-thesis-to-a-longlist">Example</a> &nbsp;|&nbsp;
  <a href="#quick-start">Quick start</a> &nbsp;|&nbsp;
  <a href="docs/ranking.md">The ranking and its test</a> &nbsp;|&nbsp;
  <a href="docs/architecture.md">Architecture</a>
</p>

Private equity firms search for companies that nobody has put up for sale. The search starts with a thesis, a few
sentences about the kind of company, and ends with a longlist. Scout does this step for Norway, with the public accounts of
every limited company with 20 employees or more. It says why each company is on the list, and it has been tested on
companies that were really bought. [Swedish companies](#swedish-companies) can be added.

## From a thesis to a longlist

You write:

> Plumbing, heating and ventilation installers in Western Norway with sales of 50 to 500 million kroner, profitable and
> family-owned.

An open language model on your computer reads it into conditions. You can change each one:

| Your words | Condition |
| --- | --- |
| plumbing, heating and ventilation installers | The business, compared with what each company says it does |
| in Western Norway | Rogaland, Vestland and Møre og Romsdal |
| sales of 50 to 500 million kroner | Revenue from 50 to 500 million |
| profitable | Operating margin of at least 0% |
| family-owned | *Check by hand.* Public accounts don't say who owns a company |

27 of 16,467 companies meet them. The page puts those first that look most like companies that private equity bought before:

![The conditions, 27 marked companies among all others, and the top of the longlist with the reasons for each rank](docs/images/longlist.png)

Each red mark is a company on the list, and each grey one another company in Norway. The list also shows that two of the 27
were sold in 2025, both to the same group of a private equity firm. They are probably not for sale, but they show that
somebody else has had this thesis. The next step is yours: open a company, read its accounts, and find out who owns it.

## Why trust it

| Question | Answer |
| --- | --- |
| Does the ranking work? | Private equity bought 25 companies in 2026 that could be ranked before. **17 were among the first 1,000 of 5,750.** Chance would find 4. The ranking had learned from the deals of 2025 only |
| Does it look into the future? | The code reaches the accounts only through a day, and sees only what was public then. The list of companies is today's, see [what can still be wrong](docs/ranking.md#read-this-before-you-rely-on-it) |
| Does the language model make things up? | It never picks a company. It fills in a form, and each limit has to come from your text. A number that you did not write is left out |
| Are the accounts right? | [nordfilings](https://github.com/cesarsotovalero/nordfilings) checks that they add up. Where they don't, the page says so |

The test also found a limit. The sector does most of the work, because the same kind of company was bought again: 15 of the
25 are installers and other building trades. The accounts add little. [Read the whole test](docs/ranking.md), with what can
be wrong with it.

## What you can use it for

- **Start a search.** Get a first longlist in a minute, change a condition, and see the list change at once.
- **Find add-ons.** Open a company and see others that do the same, or only those with at most a third of its revenue.
- **Know who was bought.** 187 sales of Norwegian companies in 2025 and 2026 with buyer, date and public notice, also as a
  [file](deals/deals.csv). Lists mark companies that were sold lately.
- **Test your own idea.** Change the ranking in `src/rank.rs`, run `scout backtest`, and see if it finds more deals.

## Quick start

You need [Rust](https://rustup.rs) 1.100, [Node](https://nodejs.org) 24 and [Ollama](https://ollama.com). The models run on
your computer, so your thesis stays there. You need no key and pay nothing.

```sh
git clone https://github.com/cesarsotovalero/scout && cd scout
npm --prefix web ci && npm --prefix web run build
cargo install --path .

ollama pull embeddinggemma && ollama pull ministral-3:3b

scout sync        # about an hour: 17,000 companies and 50,000 yearly accounts
scout embed       # half an hour without a graphics card
scout serve       # open http://localhost:8080
```

To try it first, `scout sync --min-employees 250` downloads the largest 900 companies in a few minutes.

For Linux and macOS there are also [ready-made programs](https://github.com/cesarsotovalero/scout/releases). With one of
them you need only Ollama. Run it in the unpacked folder, where it finds the web interface.

| Command | What you get |
| --- | --- |
| `scout sync` | Companies and accounts from the public registers. Run it again to update |
| `scout sync-sweden <folder>` | [Swedish companies](#swedish-companies) from files that you downloaded |
| `scout embed` | What each company does, as vectors, for the search by business |
| `scout thesis "…"` | The longlist in the terminal, or with `--json` for other programs |
| `scout backtest` | The test on past deals |
| `scout serve` | The web interface and the [HTTP API](docs/architecture.md#api) |

Any other server with the HTTP interface of OpenAI works too. Set `SCOUT_MODEL_URL`, `SCOUT_CHAT_MODEL`,
`SCOUT_EMBEDDING_MODEL` and, if it asks for one, `SCOUT_MODEL_KEY`.

### Swedish companies

Bolagsverket, the Swedish companies registration office, publishes its register and the digital annual reports as open files.
Its site turns programs away, so you download the files in a browser, all into one folder:

1. The register: [bolagsverket_bulkfil.zip](https://vardefulla-datamangder.bolagsverket.se/bolagsverket/bolagsverket_bulkfil.zip)
   (250 MB, names, purposes and addresses) and
   [scb_bulkfil.zip](https://vardefulla-datamangder.bolagsverket.se/scb/scb_bulkfil.zip) (70 MB, industries).
2. One or more [weekly files of annual reports](https://vardefulla-datamangder.bolagsverket.se/arsredovisningar/). A week
   comes in parts. **Start with the first part of a week, such as `51_1.zip`.**

The later parts can have only small companies. The one tested so far, `51_6.zip`, has only companies founded since 2024, and
the largest has 16 employees. Scout keeps companies with 20 employees or more, so this part alone adds none. The reports are
in the order of the organisation number, and older companies have lower numbers. So the first part should have the older and
larger companies, but nobody has checked that yet.

```sh
scout sync-sweden ~/Downloads/sweden   # seconds for each weekly file
scout embed
```

Swedish companies then appear next to the Norwegian ones, and a thesis can ask for Sweden or for one of its counties. To see
smaller ones too, such as those in `51_6.zip`, add `--min-employees 5` to the first command. The [limits](#limits) say what
to expect.

## How it works

### From a thesis to a longlist

```mermaid
flowchart LR
    thesis["Your thesis"] --> model["Open model<br/>fills in a form"]
    model --> check{"Limit is in<br/>the thesis?"}
    check -- yes --> screen["Conditions<br/>you can change"]
    check -- no --> out["Left out,<br/>and shown"]
    screen --> filter["Keep companies<br/>that meet them"]
    filter --> rank["Rank by likeness<br/>to past buyouts"]
```

### How the ranking is tested

```mermaid
flowchart LR
    a["Accounts known<br/>at the end of 2024"] --> fit["Learn weights"]
    b["Deals of 2025"] --> fit
    fit --> score["Rank 5,750 companies"]
    c["Accounts known<br/>at the end of 2025"] --> score
    score --> compare{"Where are they<br/>in the ranking?"}
    d["Deals of 2026"] --> compare
```

| Read more | |
| --- | --- |
| [The ranking and its test](docs/ranking.md) | The scorecard, the results, what can be wrong, how the deals were collected |
| [Architecture](docs/architecture.md) | Modules, how a thesis is read, decisions, API, tests with a model |
| [Contributing](CONTRIBUTING.md) | Terms, commands, rules |
| [Past deals](deals/deals.csv) | 187 sales with links to the public notices |

## Limits

- Norway is complete, Sweden is not. A Swedish company is there only if its annual report was filed digitally and is in a
  weekly file that you downloaded. The import was tested on one weekly file with 654 reports.
- The ranking has learned from Norwegian deals. Nobody has tested how well it works for Swedish companies.
- The accounts are the totals that companies register, so there is no EBITDA and no split of revenue. A limit on revenue
  counts in Norwegian or Swedish kronor, whichever the company uses.
- Only today's employees, places and industries are public. A company that was larger before is judged by today.
- Nothing about owners, and so no way to see if a company is family-owned or already owned by a fund. Scout lists such
  conditions under *Check by hand*.
- A high rank means that similar companies were bought before. It does not mean that a company is for sale or worth its
  price.

Next: Swedish deals, to test the ranking there, notices of new deals read automatically, and the first blind test with the
deals of 2027.

## Data

| Source | What | Licence |
| --- | --- | --- |
| [Company register](https://data.brreg.no/enhetsregisteret/api/docs/index.html), Brønnøysund Register Centre | Names, industries, purposes, places, employees | [NLOD](https://data.norge.no/nlod/no) |
| [Register of company accounts](https://data.brreg.no/regnskapsregisteret/regnskap/swagger-ui/index.html), Brønnøysund Register Centre | Yearly accounts | [NLOD](https://data.norge.no/nlod/no) |
| [Company register and annual reports](https://vardefulla-datamangder.bolagsverket.se/arsredovisningar/), Bolagsverket | Names, purposes, places, yearly accounts and employees | Open data, reports under [CC0](https://creativecommons.org/publicdomain/zero/1.0/) |
| [Business register](https://www.scb.se/vara-tjanster/oppna-data/vardefulla-datamangder-hvd/), Statistics Sweden | Industries | Open data |
| [Norwegian Competition Authority](https://konkurransetilsynet.no) | Facts about notified deals, collected by hand | Each deal links to its notice |

Scout reads companies, not people. It leaves out sole proprietors, and never stores names of owners, board members or
managers. Of a Swedish annual report it keeps the numbers and not the text, because the text names people.

## Cite

GitHub shows the citation under *Cite this repository*. It comes from [CITATION.cff](CITATION.cff).

## Disclaimer

For research and education. Not investment advice. A personal project, built only from public data. It is not affiliated
with or endorsed by any employer, company, investor or public body named here.

## Licence

[MIT](LICENSE)
