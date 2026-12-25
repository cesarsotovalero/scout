# Contributing to Scout

From an investment thesis to a ranked, explained longlist of private companies, tested on past deals. Rust program in `src`,
React interface in `web`, past deals in `deals`. Read `docs/ranking.md` before changing the ranking and
`docs/architecture.md` before changing how a thesis is read.

## Commands

```sh
cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test
cd web && npm run lint && npm test && npm run build
cargo run --release -- backtest                                # needs `scout sync`

# These need a model server, and the second one also the companies with their vectors.
cargo test --test theses -- --ignored --nocapture              # are 24 theses read correctly?
cargo test --test businesses -- --ignored --nocapture          # are companies found by what they do?

# The interface with live reload. It asks the server on port 8080.
cargo run --release -- serve
cd web && npm run dev
```

## Terms

- **Thesis**: what an investor wants to buy, in plain words.
- **Screen**: the conditions of a thesis that can be checked: business, sectors, places, ranges.
- **Longlist**: the companies that meet a screen, best ranked first.
- **As of**: the day from which the ranking looks at the world. It knows nothing later.
- **Known on**: the day accounts became public. For Norway, the last day of the year in which they were filed. For Sweden, the
  day a report was added to a weekly file.
- **Measure**: a number from the accounts, such as the operating margin.
- **Input**: something the scorecard can look at: a measure or the sector.
- **Band**: one of six ranges of a measure with the same number of companies.
- **Fit**: how close the business of a company is to the text it is compared with.
- **Add-on**: a small company that a larger one in the same business could buy.
- **Investor**: the private equity firm behind a buyer.

## Rules

- Get accounts only through `Company::known(as_of)`. Anything else can leak the future into the ranking.
- Choose and fit with the deals of the learning year. The deals of the test year are for the report only.
- A model fills in the screen and nothing else. It never picks, ranks or describes a company.
- A limit that the thesis does not state is left out, and the page says so.
- No personal data. No names of owners, board members or managers, in the code, the deals, the database or the interface.
- Public data only, and each deal has a link to its public notice.
- If a number in the docs changes, change it in the README, `docs/ranking.md` and `docs/architecture.md`.
