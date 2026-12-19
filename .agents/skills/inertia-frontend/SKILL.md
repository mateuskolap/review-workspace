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

Every visual control is built on the [Liquid Glass](https://liquidglass.onemorethink.dev/docs) kit, copied verbatim into `resources/js/components/liquid-glass/` (excluded from lint and format). Its own skill lives in the kit's repository (`skills/liquid-glass`); these are the rules this app follows:

- Never edit the kit's files. Customize only through props, `className`, and `--glass-tint`. To update it, copy the new version over the folder and keep `@ui-sdk/core` and `@ui-sdk/react` pinned to the version it asks for.
- Wrap the kit in the app's `Base*` components (`BaseButton` → `GlassButton`, `BaseModal` → `GlassDialog`, `BaseInput` → `GlassInput`, `BaseSwitch` → `Switch`, `SegmentedControl` → `GlassTabs`, `BaseSelect` → a UI SDK combobox on `GlassPopup`) and use those in pages, so a look changes in one place.
- Glass goes on controls (buttons, button groups, tabs, fields, selects, switches, dialogs, toasts). Panels, lists, cards, badges, and the diff are never glass.
- The screen is the kit's recipe: the sidebar and the content are `panel`s (the utility in `app.css`: 24 px corners, translucent `--panel`) floating 12 px apart over the ambient light painted on `<body>` (radial gradients only, which the glass can see). The content panel scrolls inside itself (`scroll-region`), so pages fill it instead of the window. Cards inside a panel use `rounded-2xl`; columns inside a page share the panel's background and split with borders.
- Content inside a panel follows Apple's inset grouped style: use `GroupedList`/`GroupedListItem`/`GroupedListLink` for lists, `IconTile` for an icon beside a row or on a card, and `Pill` for short labels (change type, branch, status). They draw on the `fill`, `fill-hover`, `fill-strong`, and `separator` tokens: no borders, no dividers across the whole block, no rectangular badges. A card is `rounded-[20px] bg-fill` with the `pressable` classes when it opens something.
- Secondary and ghost buttons are clear glass, since the ambient light gives them something to bend; primary and danger stay tinted with their colour.
- Over a flat card (a list row, a toolbar on a card), give buttons and groups `material="tinted"` with a `bg-*` token class; `BaseButton` picks the material per variant.
- Row heights are 32, 40, or 48 px (`sm`, `md`, `lg`); keep at least 8 px between glass buttons.
- `GlassButtonGroup` needs an `aria-label`, and its items are plain `GlassButtonGroupItem`s, never a `GlassButton`.
- In pages, use `BaseButtonGroupItem` (it wraps `GlassButtonGroupItem` and adds the `glass-item` feedback: a glow that follows the pointer and a springy press) so every grouped button answers the pointer on its own. A choice among a few that navigates or filters (the review tabs) is a group of these with `aria-pressed` on the picked one, not `GlassTabs`.
- A dialog follows the kit's Apple-alert layout: a title always, answers in `GlassDialogFooter` with Cancel first and the main action `variant="solid"`, no padding or radius overrides, and scrolling only inside a `min-h-0 overflow-y-auto` child. Use `alert` for confirmations, with `GlassDialogClose action={…}` returning a Promise for the request.
- A short form (register or edit a record) opens in a dialog over the page it belongs to, never on a page of its own: its resource leaves out `create` and `edit`, and the handler answers with `Redirect::back()`. Turn off `BaseModal`'s `scrollable` for a form that fits the screen.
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
