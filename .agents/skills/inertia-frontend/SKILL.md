---
name: inertia-frontend
description: Builds Inertia v3, React 19, TypeScript, and Tailwind frontend pages and forms in a Laravel for Rust application, with visual components from the Liquid Glass kit. Use when creating or editing files under resources/js/, resources/css/, resources/views/, building or styling any visual component, or wiring Inertia responses and shared props.
---

# Inertia Frontend (React 19 + TypeScript + Liquid Glass + Vite Plus)

Consult `<docs>/inertia.md` (via `node .agents/skills/writing-laravel-rust-apps/scripts/docs-path.mjs`) for Laravel for Rust's server-side Inertia integration (rendering, deferred/live props, flash data, error pages, SSR, and testing). For client-side Inertia v3 APIs (`@inertiajs/react`, `<Form>`, `useForm`, persistent layouts, manual visits, scroll management), you can also consult the official Inertia docs at https://inertiajs.com/docs/v3—just note that server-side examples there are written in Laravel PHP, so always check the installed `<docs>/inertia.md` for the Rust API.

## Layout

- `resources/js/app.tsx` — Inertia client entry point (default layout, Lucide defaults).
- `resources/js/pages/` — Page components matching `inertia::render("Posts/Index", ...)` → `resources/js/pages/Posts/Index.tsx`.
- `resources/js/pages/Error.tsx` — Custom Inertia error page.
- `resources/js/components/liquid-glass/` — The Liquid Glass kit (see below).
- `resources/views/app.html` — Root HTML template.
- `resources/css/app.css` — Tailwind CSS v4 entry point.
- `src/http/middleware/handle_inertia_requests.rs` — Shared props and the error page; override the root view or asset version here.

Put reusable components in `resources/js/components/`, layouts in `resources/js/layouts/`, hooks in `resources/js/hooks/`, and shared types in `resources/js/types/`. Keep types used by only one page in the page file.

## Backend-to-Frontend Conventions

- Render pages from `web` routes using `inertia::render("Resource/Page", props! { ... })`. Inertia routes must run `HandleInertiaRequests` (registered on the `web` middleware group in `src/app.rs`).
- Pass only the props the page needs—avoid dumping sensitive columns (like password hashes or tokens) into serialized props.
- Use `HandleInertiaRequests::share` for shared props, such as an authenticated user summary or the app name.
- For a one-time message after a form submission, call `inertia::flash` before returning the redirect. Read the message from `usePage().flash` and check its type before rendering it, for example with `typeof toast === 'string'`.
- The starter's `props.status` comes from session flash, such as a notice set with `Redirect::with` before Inertia middleware runs. See `inertia.md#expired-pages` in the installed docs for that pattern.
- Return `redirect!(...)` or `Redirect::to(...)` after `POST`/`PUT`/`PATCH`/`DELETE` handlers so Inertia follows the redirect cleanly. Validation errors automatically redirect back with errors attached to the form.

## React 19, Inertia v3 & Tailwind v4 Conventions

- Write function components in `.tsx`, one default export per file, with props typed by an `interface Props`. Pass `ref` as a plain prop (React 19), without `forwardRef`.

- Type every page component's props explicitly to match the Rust `props! { ... }` payload.
- Type a relationship as optional when the page can receive it unloaded. For example, `comments?: Comment[]` distinguishes an omitted relationship from an empty list of loaded comments.
- Always use Inertia's `<Link>` component (not `<a>` tags) for internal links so navigation stays client-side.
- Prefer Inertia's `<Form>` component from `@inertiajs/react` for form submissions (it handles CSRF, validation errors, `processing`, and resets cleanly). Use `useForm` only when you need programmatic control, and never submit raw `<form>` elements without Inertia.
- Always handle the initial `undefined` state with a loading or skeleton state when rendering deferred props.
- Configure Tailwind CSS v4 theme tokens in `resources/css/app.css` with `@import "tailwindcss";` and `@theme` (do not create a `tailwind.config.js`). Avoid deprecated v3 utilities (`bg-opacity-*` → `bg-blue-500/50`, `flex-shrink-*` → `shrink-*`, `flex-grow-*` → `grow-*`), prefer `gap-*` over margins for spacing between siblings, and match existing `dark:` variants. `dark:` follows `data-theme='dark'` on `<html>`, which always holds the theme in use (`light` or `dark`, never `system`) because the glass components read it.
- If SSR is enabled, keep initial server and client renders identical—pass timestamps, locale, or random values from Rust props, or initialize browser-only state inside `useEffect`.
- If frontend changes aren't appearing or you hit a Vite manifest error, run `npm run build` (or ensure `npm run dev` is running).
- For Inertia DevTools through a tunnel, check `inertia.md#inspecting-requests-with-devtools` and allow the development hostname in `INERTIA_DEVTOOLS_HOSTS` only in the local environment.

## Liquid Glass

The controls move like the [Liquid Glass](https://liquidglass.onemorethink.dev/docs) kit, copied verbatim into `resources/js/components/liquid-glass/` (excluded from lint and format), but the look is deliberately quiet: flat at rest, alive when used (decision 63 in `docs/spec.md`). Its own skill lives in the kit's repository (`skills/liquid-glass`); these are the rules this app follows:

- Never edit the kit's files. Customize only through what it exports: props, `className`, `--glass-tint`, and `GlassLayer`. To update it, copy the new version over the folder and keep `@ui-sdk/core` and `@ui-sdk/react` pinned to the version it asks for.
- The intensity lives in one file, `resources/js/glass.ts`: `controlGlass` for buttons, groups, and fields, `surfaceGlass` for dialogs and toasts, and the strength of a press's flash. Never tune the optics in a component, and never use a kit control that does not take these values (`GlassButton`, `GlassButtonGroup`, `GlassSelect`, `GlassDropdownMenu`): they come at full strength.
- Use the app's `Base*` components in pages, so a look changes in one place: `BaseButton`, `BaseButtonGroup` (with `BaseButtonGroupItem` and `BaseButtonGroupText`), `BaseInput`, `BaseTextarea`, `BaseSelect`, `BaseMenu`, `BaseModal` (with `BaseModalClose`), `BaseSwitch`, and `SegmentedControl`.
- A neutral control takes its body from the `control` utility in `app.css` (opaque `--control` fill, hairline border); the glass reads its colour from there. Panels, lists, cards, badges, and the diff are never glass. For something pressable that is not glass, use `springy` (a capsule) or `pressable` (a row, a card).
- Anything that opens from a control uses `menu-surface` and `menu-item`, as `BaseMenu` and `BaseSelect` do.
- Corners follow one concentric scale: `rounded-panel` (24 px), `rounded-card` (20 px, cards and menus), `rounded-row` (14 px, rows inside them), and `rounded-full` for controls. Do not write other radii for these.
- The screen is made of `panel`s (the utility in `app.css`) floating 12 px apart over the faint ambient light painted on `<body>`: the sidebar and the content. The content panel scrolls inside itself (`scroll-region`), so pages fill it instead of the window. Columns inside a page share the panel's background and split with borders.
- Content inside a panel follows Apple's inset grouped style: use `GroupedList`/`GroupedListItem`/`GroupedListLink` for lists, `IconTile` for an icon beside a row or on a card, and `Pill` for short labels (change type, branch, status). They draw on the `fill`, `fill-hover`, `fill-strong`, and `separator` tokens: no borders, no dividers across the whole block, no rectangular badges. A card is `rounded-card bg-fill` with the `pressable` classes when it opens something.
- Controls are 40 px tall, or 32 px (`sm`) in compact rows; keep at least 8 px between glass buttons.
- `BaseButtonGroup` needs an `aria-label`, and its items are `BaseButtonGroupItem`s, never a `BaseButton`; a link goes in `render={<Link … />}`. Each item answers the pointer on its own (`glass-item`: a glow that follows it and a springy press). A choice among a few that navigates or filters (the review tabs) is a group of these with `aria-pressed` and a fill on the picked one, not `SegmentedControl`.
- A dialog is a `BaseModal` and follows the kit's Apple-alert layout: a title always, answers in `footer` with Cancel first and the main action `variant="primary"`, and scrolling only inside its own body. Use `alert` for confirmations, with `BaseModalClose action={…}` returning a Promise for the request.
- A short form (register or edit a record) opens in a dialog over the page it belongs to, never on a page of its own: its resource leaves out `create` and `edit`, and the handler answers with `Redirect::back()`. Turn off `BaseModal`'s `scrollable` for a form that fits the screen.
- Every wait looks the same (decision 76): `Working` for an area whose content is on its way, with an icon, what is being done, and the outline of what is coming; `loading` on `BaseButton`, `BaseSelect`, and `BaseModalClose` for a control; and `Spinner`, with `shimmer` on the text beside it, for a line. Never a spinning icon or a plain "loading" text. A result that arrives in front of the reviewer makes an entrance: `useArrival` says when, `arrive` on the parent of its blocks, and `sheen` on its card. All of them stand still for who prefers reduced motion.
- Short notices go through `toast` from `glass-toast`; the single `GlassToaster` lives in `AppLayout`.
- Write every kit label that defaults to English in Portuguese (`clearLabel`, the toaster's `labels` and `aria-label`).
- Page shortcuts pause while any element with `aria-modal="true"` is open, which covers the kit's dialogs and alerts.

## Verification Commands

```sh
npm run types:check   # TypeScript typecheck (tsc --noEmit)
npm run check         # Vite Plus lint/format check
npm run build         # Production frontend build
npm run build:ssr     # Production client + SSR build
```
