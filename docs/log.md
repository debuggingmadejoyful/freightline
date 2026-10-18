# Session log

Append a dated entry per session: what changed, what was learned, reference numbers.
Newest at the bottom.

## 2026-10-18 Milestone 1 built

Scaffolded the workspace, wrote the sim and CLI, five tests, first commit `eb63dec`.

Lessons:

- The first route test lost money on a correct market. One truck five tiles from a farm
  took every unit the moment it was produced, so the farm's stock sat near zero and its
  price near the 4x ceiling, while the town glutted and its price fell to the floor. TT
  orders are blind to price. Fix: margin-aware loading (buy only under 80% of the next
  stop's bid) and full-load waiting. This turned a bug into the core mechanic.
- Running cost of 30 a day was more than a 1,000-person town spends on grain at base price.
  Set to 3 a day, matching TT's ratio of purchase price to running cost.
- Generation handed each town two industries of the same kind twice over before settling
  on one farm per town plus a cycle of colliery, power station, works.
- Towns at 1/60 leak settle at exactly half supply with zero growth when untransported,
  which is a clean baseline: service is the only way to grow a town.

Reference numbers, seed 1, `scenarios/first_routes.txt` then run to day 3600:

| measure | value |
| --- | --- |
| cash | 279,700 |
| loan | 150,000 |
| net worth | 129,700 |
| cargo sold, last year | 120,715 |
| cargo bought, last year | 92,743 |
| Eastwick population | 3,475 from 2,897, 75% supplied |
| other towns | unchanged, 50% supplied |
| Eastwick Power Station scale | 1.63 after year one |

With no transport at all, day 3600: every town at 50%, populations within 0.5% of start,
farms and collieries producing at scale 1.00, works and power stations idle at 1.00.
