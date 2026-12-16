# Mac and web side by side (TRK-398, lot 1)

The web app should look like the Mac app. This page is the starting point: 12 screens, Mac next
to web, the differences ranked, and where the Mac values live as data. It changes nothing in the
product.

## What was compared

12 screens, each in 4 variants (light and dark, 1440x900 and 1024x700), so 48 pairs. One contact
sheet per variant is in `docs/shots/look-mac-web/` (left: Mac, right: web):

| Variant | Sheet |
|---|---|
| light, 1440 | `docs/shots/look-mac-web/look-mac-web-light-1440.jpg` |
| dark, 1440 | `docs/shots/look-mac-web/look-mac-web-dark-1440.jpg` |
| light, 1024 | `docs/shots/look-mac-web/look-mac-web-light-1024.jpg` |
| dark, 1024 | `docs/shots/look-mac-web/look-mac-web-dark-1024.jpg` |

Screens: my issues, inbox, team issues, board, issue, projects, cycles, views, documents,
settings (preferences), command palette, new issue.

Limits, stated plainly:
- The data differs on purpose (the Mac uses its built-in fixture, the web a seeded demo
  database), so only layout, shape and colour are compared, never content.
- The Mac shots come from an installed `0.2.0-beta.8` build; `main` is one beta ahead. Values
  below that come from `crates/ui/src/theme.rs` are read from `main`.
- English only: the Mac capture tool has no language switch yet (Desktop could add one).
- The differences are read from the shots, not measured with a ruler. A lot that touches one of
  them measures it first.

## The 9-component anatomy sheet

Owned by Desktop (3 points, same ticket). Not part of this PR.

## Differences, ranked

"Share" is how much of the app the difference touches. Each one names the lot that should take it.

| # | Difference | Mac | Web today | Share | Lot |
|---|---|---|---|---|---|
| 1 | Group header in lists | A rounded band, tinted per status, full row | Flat row, no band | every list | TRK-433 |
| 2 | Filter tabs and header buttons | Tabs with a border; icon buttons are round | Active tab only is a pill; icon buttons are flat | every list | TRK-432 |
| 3 | Label chips on rows and cards | Bordered pill with a dot | Dot and text, no pill | every list, board | TRK-433 |
| 4 | Buttons, focus, popovers | Pill buttons of 28, 1 px focus ring, popover radius 14 | Shadcn defaults (32, radius 8, 3 px focus halo) | everywhere | TRK-432 |
| 5 | Command palette | Narrower, taller rows, current issue shown as a chip | Wider, denser rows, page commands | palette | TRK-432 |
| 6 | Issue page | Properties inside the page; comments as bordered cards | Properties in a full-height pane with a divider; comment box only | issue | TRK-434 |
| 7 | Settings pages | Sections with a title and hint, segmented controls, toggles | One bare card per setting, a dropdown for theme, few sections shown | settings | TRK-434 |
| 8 | Board cards and columns | Compact cards, column header with `...` and `+` | Larger cards, wider columns | board | TRK-434 |
| 9 | Projects | List grouped by status with health, lead, target | Table with its own column set and view tabs | projects | TRK-434 |
| 10 | Inbox | Larger avatars, illustrated empty state | Smaller avatars, line icon | inbox | TRK-433 |
| 11 | Sidebar | Active row radius 10, Favorites section, no Drafts | Active row similar; has Drafts and Views sections | all | TRK-433 |
| 12 | Cycles, views, documents | Compact rows; documents show a team tag and a time | Looser rows; no tag column | 3 screens | TRK-434 |

What is already the same: colours, fonts, the 244 sidebar, the rounded content window, row
height, header height, board column width token. These come from `theme.rs` through
`apps/web/scripts/tokens.ts`.

## The Mac values as data

`apps/web/src/styles/tokens.json` holds every light and dark colour of `crates/ui/src/theme.rs`
and its sizes. It is generated next to `tokens.css` by `bun run tokens`. `bun run check` fails
when it is stale (`bun scripts/tokens.ts --check`), and `src/styles/tokens-json.test.ts` checks
its shape and that it agrees with `tokens.css`.

## Reproduce the shots

- Mac: `tracklet --capture out.png --route <route> --theme light|dark --size 1440x900 --scale 1`
  (routes `my-issues`, `inbox`, `team`, `board`, `issue`, `projects`, `cycles`, `views`,
  `documents`, `settings-preferences`, `palette`, `create`).
- Web: the production build against the seeded e2e database (`apps/web/README.md`), signing in
  as the first demo person and screenshotting each path in a Playwright test.
