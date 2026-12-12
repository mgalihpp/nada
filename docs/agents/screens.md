# Brief: building Nada screens

Read `docs/agents/frontend.md` first. This brief adds the rules for filling page bodies.

## Ground truth

- The design is in `docs/design/*.dc.html`. Match it exactly: layout, spacing, type sizes, colours, copy (Indonesian), states. Each screen has a desktop file (`D*`) and a mobile file (`M*`). One page component serves both through responsive classes (`lg:` is the desktop breakpoint, 1024 px).
- Behaviour is in `docs/PRD.md` (features, flows, states) and `docs/SDD.md` (frontend section).
- The wire contract is `crates/api-types`. Server routes are in `crates/server/src/routes/*.rs`.

## What already exists (use it, do not rebuild it)

- Shell, player, queue, full player, lyrics, hotkeys, gestures: `crates/web/src/shell`, `src/player`.
- Contexts: `use_context::<Player>()`, `use_context::<Session>()`, `use_context::<Store>()` (likes and `epoch()` for refetch), `use_ui()` (song menu, confirm dialog, overlays), `use_toaster()` (info, error, undo, action).
- Components in `src/ui/`: `PageHeading`, `AuthFrame`, `TrackList`, `TrackRow`, `Card`, `Shelf`, `Cover` with `Art::*`, `Button`, `IconButton`, `Chip`, `Tag`, `Skeleton`, `SkeletonRows`, `EmptyState`, `ErrorState`, `Dialog`, `Sheet`, `ContextMenu`, `Icon`.
- API: `crate::api::*` functions returning `ApiResult<T>`.
- Formatting: `crate::format::*`.

## Rules

- Each page lives in its own file `src/pages/<name>.rs`. You own only the page files your task lists, plus new files you create.
- You may add new shared components as NEW files under `src/ui/` (prefix the file with your task letter, e.g. `ui/a_avatar.rs`) and register them with one `pub mod` line in `src/ui/mod.rs`. Do not change existing shared files. If an existing component needs a change, report it instead.
- Every page has a loading state (skeleton shaped like the content), an empty state and an error state with "Coba lagi" (D15/M22).
- Refetch with `use_resource` keyed on `store.epoch()` so mutations elsewhere refresh the page.
- No `document::eval`, no `document::Title`, no `dangerous_inner_html`. The CSP forbids eval. Browser access goes through `src/platform/`.
- Accessibility: real buttons and links, labels on icon buttons, focus order, `aria-current` on the active nav item, keyboard operable.
- Keep LF line endings. Do not commit.

## Environment (Windows, drive C: is nearly full)

- For every cargo, dx and npm command, export `TMP=D:/Document/Code/nada-rust/target-tmp` and `TEMP=D:/Document/Code/nada-rust/target-tmp`, and use `-j 4`.
- Use your own target dir: `CARGO_TARGET_DIR=D:/Document/Code/nada-rust/target-web-<letter>`. Two builders run at once; separate target dirs keep them from fighting.
- The backend is already running on `http://localhost:3000` (registration open). Do not start, stop or rebuild it. Dev DB is `postgres://nada@localhost:5433/nada`, filled by `scripts/seed-dev.sh` (accounts in `data/dev-accounts.txt`, e.g. `nada_seed`; admin `admina`).
- ffmpeg is currently missing on this machine, so the worker is off: new uploads stop at status `processing` and never become `ready`. Existing seeded tracks play fine. Build and check the upload UI up to that point and say so in the report.
- Cookies ignore the port, so two dx servers on `localhost` share one session. Use `http://localhost:<your port>` and do not log out other builders; if sessions clash, use a different account.
- Run `dx serve` on your own port (task A 8081, task B 8080, task C 8082, task D 8083). Signed media URLs point at port 8080, so they load when the task B server (or any dx on 8080) is running; if images fail on your port, that is why.
- Test accounts: register through the UI or `POST /api/v1/auth/register` on your dx port. Write each account you create as `email username password` into `data/dev-accounts.txt` (gitignored). Read that file first and reuse accounts that already exist.

## Verify

- `cargo test -p web` and `cargo check -p web --target wasm32-unknown-unknown` pass with no warnings.
- Open each of your pages in the browser pane at 1280x800 and 390x844, signed in with a real account and real data, and compare with the design file. The local `.dc.html` files may render incompletely because their `support.js` is missing; read their inline styles for exact sizes and colours, and screenshot them when they do render. Fix differences you can see.
- Stop every dx server you started.

## Report

Pages built, components added, screenshots compared, differences left, bugs in shared code or the API you found, files changed.
