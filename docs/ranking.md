# The ranking and its test

Scout puts companies in order by how much they look like the companies that private equity firms bought before. This page
says how, and how far you can trust it.

## What was known when

A ranking that has seen the future always looks good. So each set of accounts has a day on which it became public, and
the only way to the accounts in the code is through a day: `Company::known(as_of)`.

The Norwegian register shows the year in which accounts were filed, not the day. Scout counts them as known on
31 December of that year, so it never uses accounts too early.

This page is about Norway. Swedish companies get their rank from the same scorecard, but they are in neither the learning
nor the test, because the deals are Norwegian. A Swedish report counts as known from the day it was added to a weekly file. It
also has the numbers of the year before, and Scout uses them until the report of that year itself is there.

| | Ranked as of | Deals watched | Companies ranked | Deals ranked |
| --- | --- | --- | ---: | ---: |
| Learn | 31 December 2024 | 2025 | 5,320 | 29 |
| Test | 31 December 2025 | 2026 | 5,750 | 25 |

Only companies with a revenue of at least NOK 100 million are in the test. A buyer has to notify the competition authority
only if the company has a turnover above that, so nobody can tell from the notices whether a smaller company was bought.

## The scorecard

1. Ten inputs are measured for each company: the sector, and nine numbers from the accounts, such as revenue, operating
   margin, growth and equity ratio. The page shows the definition of each.
2. Each number is cut into six bands with the same number of companies in each. A missing number is a band of its own.
3. A logistic regression gives each band and each sector a weight. A strong pull to zero keeps a handful of deals from
   moving a weight far.
4. The score is the sum of the weights. So the bars on the page of a company are the score itself, not an explanation
   made up afterwards.

An input has to earn its place. Starting from none, the one that helps most is added, until none raises the result by half
a percentage point. This is measured inside the learning year only, by hiding a fifth of the companies at a time. With the
deals of 2025, two inputs passed: **sector** and **operating margin**.

For the ranking you see on the page, the same steps run again with the deals of both years.

Many companies have the same sector and the same bands, and so the same score. They share a rank, the middle of the places
they fill. If the first 100 places end inside such a group, a deal in it counts as a fraction.

## Result

`scout backtest` prints this table in about a second:

| Ranking | Right order | Found in the first 100 | 500 | 1,000 |
| --- | ---: | ---: | ---: | ---: |
| **Scorecard** | **81% ± 11** | **4** | **14** | **17** |
| All ten inputs | 73% ± 10 | 1 | 8 | 12 |
| Sector only | 78% ± 12 | 3 | 15 | 17 |
| Accounts only | 59% ± 10 | 0 | 1 | 6 |
| Largest revenue first | 44% ± 10 | 0 | 1 | 2 |
| Highest margin first | 64% ± 9 | 0 | 1 | 4 |
| Chance | 50% | 0 | 2 | 4 |

![Where the 25 companies stood in the ranking. 17 are among the first 1,000 of 5,750](images/deals.png)

*Right order* is how often a company that was bought ranks above one that was not (the area under the ROC curve), with a 95%
interval.

What this says:

- **The sector does most of the work.** Private equity firms in Norway kept buying the same kind of company. In 2026, 15 of
  the 25 were installers and other building trades: electricians, plumbers, ventilation. Most went to groups that buy many
  of them.
- **The accounts alone say little.** The operating margin adds three points to the sector. That is less than the
  uncertainty.
- **More inputs made it worse.** 29 deals are too few to learn from ten inputs.

## Read this before you rely on it

- **It is not a blind test.** The first version used all ten inputs, and its result on the deals of 2026 was 73%. The rule
  that chooses inputs was added after that. It uses only the deals of 2025, but the decision to add it was made with the
  result of 2026 in sight. The deals of 2027 will be the first blind test.
- **The sample is small.** One more or one fewer deal in the first 500 moves the result by four points.
- **It learns the fashion of last year.** When buyers move on to other sectors, the ranking is late.
- **Some companies are missing.** The register forgets the accounts of companies that were merged away or deleted. Nine of
  the 57 deals of 2025 were lost that way, and with them companies that went bankrupt. None of the 38 deals of 2026 was
  lost.
- **Small companies are missing.** Scout downloads companies with 20 employees or more today. Eight of the 38 deals of 2026
  were smaller, and five more had less than NOK 100 million of revenue in their last known accounts.
- **It says nothing about price or owners.** A high rank means that similar companies were bought. It does not mean that
  this one is for sale, or a good investment.

## The deals

[`deals/deals.csv`](../deals/deals.csv) has 187 sales of Norwegian companies notified to the
[Norwegian Competition Authority](https://konkurransetilsynet.no) in 2025 and 2026. 95 of them went to private equity. Each
line has a link to the notice.

How the list was made, by hand from the public notices:

- `company` is the operating company. If a holding company was sold, it is the largest operating company below it, and
  `target` is the name in the notice.
- `investor` is filled if a firm that manages money of outside investors is behind the buyer, directly or through a company
  it owns. That covers private equity, infrastructure and growth funds. It does not cover family offices and listed or
  industrial groups. Where the notice does not name the firm, it comes from the firm's own website.
- All deals of private equity firms are listed. Deals of other buyers are listed only if Scout knows the company. They mark
  companies that are probably not for sale, and play no part in the ranking.
- Left out: sales of assets or property, banks and insurers, joint ventures, parts of companies that got a new company
  for the sale, foreign companies, and purchases of a minority.

If you find a mistake or a missing deal, please open an issue.
