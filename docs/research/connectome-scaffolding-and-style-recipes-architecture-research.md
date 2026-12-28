# Connectome scaffolding and style recipes: what primary sources say

**Status:** active external-system research; not Connectome architecture, a plan, or delivery authority. [The framework](../architecture/code-structure-and-conventions.md) section 1.5 owns Connectome's structure and is unchanged by this record
**Coordinate:** `rrflow://rrflow-instance/data/research/connectome-scaffolding-and-style-recipes-architecture-research`
**Owner:** what primary sources say about folder taxonomies for a large React and TypeScript application, typed style recipes on Mantine, the tools that enforce structure, and the current state of the Tauri, React, Vite and TanStack stack, with the source of each statement
**Reviewed:** 2026-12-27
**How it was read:** by four delegated readers, one for each subject, through search, package registries and a fetcher that summarises pages; then written up by a fifth from their notes alone. Quotes are as the fetcher returned them. No reader opened Connectome's source or ran a tool against it. The counts under "Connectome on this day" were measured by the session in Connectome at `3cbe3a3d`

The owner asked for this on 2026-12-27: "you need to make sure you are properly researching proven scaffolding and patterns for this platform industry tech stack that is strict and mature and bleeding edge that allows me to truly have estalbished predictable file folder patterns well organized and nested taxonomy so i can truly extend with clear patterns and clear components, and app wide recipe styles per component, seciton, page" ([owner direction](../roadmap/engine-identity-owner-direction-20261130.md)).

## Where this research disagrees with the framework as written

The framework is the owner's record and stands. The research is evidence for changing it or keeping it; it changes nothing by being filed.

| Subject | The framework, section 1.5 | The research | Standing of the research's side |
|---|---|---|---|
| One feature importing another | C1: allowed, through the other feature's `index.ts` | never; composition happens above features | well supported: both methodologies read state it |
| File names | C5: a component is `PascalCase.tsx`, a hook `useThing.ts`, a schema `thing.schema.ts` | kebab-case everywhere, with a suffix for the kind (`.page`, `.section`, `.recipe`, `.queries`, `.store`) | judgement: no source compares the two on evidence |
| Inside a feature | folders by kind: `components/`, `hooks/`, `schemas/`, `services/`, `state/` | one folder for each unit, the kind in the file's suffix | judgement, with one working precedent |
| The folder named `shared` | section 1.5 has `shared/ui` and `shared/lib`; the engine-side rule in `AGENTS.md` bans the name `shared` | keeps the name and says the owner decides | not a research question |
| A layer between page and component | none | a `section`: a composed block that reads data | judgement: one methodology has such a layer under another name |

**Answered by the owner on 2026-12-28:** a feature never imports another, as a setting; the suffixes are added to the framework's names; cross-cutting code is used only once two boundaries need it. The framework's C1, C5, C9 and C10 now say so. The table above is the state before that answer; the folder's name is still open.

On the day of the research Connectome also carried its own `src/features/GOVERNANCE.md`, which forbade both cross-feature imports and index files, against C1 as it then read. On index files the sources side with neither as written: one explicit index for each feature and none anywhere else.

## Connectome on this day

| What | Count |
|---|---|
| Source files under `src/` | about 580: `features` 232, `shared` 101, `shell` 92, `routes` 54, `rrflow` 36, `editor` 21, `app` 20, `platform` 16, `devkit` 4 |
| Folders directly inside `features/runtime/` | 34 |
| Component files named `PascalCase.tsx` and named in kebab-case | 182 and 148 |
| Inline `style={{...}}` uses | 117 |
| Places where spacing or colour is set by a prop on one use of a component (a rough search) | about 275 |
| Hand-written `*.module.scss` files | 31 |
| Theme files | 1 (`src/shared/ui/theme/theme.ts`) |
| Files over 300 lines | 39 |
| `index.ts` files | 10 |
| Versions | React 18.2, Mantine 8.3, Vite 5.4, TypeScript 5.9, Zustand 4.5, arktype 2.2, Tauri command line 2.4 with api 2.10, Biome 2.5 |

## The report: gate first, then slice, then style

Connectome should adopt one composite target: subject slices under `features/`, thin file-based routes that own their pages, a counted "who imports this" placement rule, Mantine-native typed recipes at component, section and page level, and a pull-request gate built from Biome, dependency-cruiser, Knip, one structure test and one generator. Every part of that composite is backed by at least one maker's documentation, but no source prescribes the whole, and **none of the shipping Tauri + React apps surveyed demonstrates a strict frontend taxonomy**, so the assembly is a judgement and is marked as such below. The order matters more than the target: the gate goes in first, because an AI agent treats a written rule as advice and a failing check as a fact; the file moves come second; the restyling comes third, after React 19 and Mantine 9, so each component file is rewritten once. No second styling engine is recommended: Mantine's theme, Styles API, `data-*` variants and CSS modules already express base, variants, defaults and slots, and the typed part is a small `*.recipe.ts` file beside each CSS module. The two disagreeing rule sets are each half right, and the sources resolve them the same way: one explicit public file per slice, no barrel anywhere else, and no feature importing another. The research was done on 2026-12-27 from documentation and registries; nobody ran any tool against Connectome or read its source, so the tree below is a proposal to map onto the real folders, and every "replaces the hand-written script" claim needs a replay of that script's failing cases first.

### The methodologies agree on a shape that no shipping app uses

Two written methodologies give a placement rule, and they converge. Feature-Sliced Design v2.1 states one import rule, "A module (file) in a slice can only import other slices when they are located on layers strictly below", and its current version starts from pages: code stays in the page that uses it and moves down only when a second page needs it ([FSD layers](https://feature-sliced.design/docs/reference/layers), [FSD v2.1 migration](https://feature-sliced.design/docs/guides/migration/from-v2-0)). bulletproof-react gives the plainer version: code used by one feature lives in it, features do not import each other, the app composes them, and "the code should flow in one direction" ([bulletproof-react structure](https://github.com/alan2207/bulletproof-react/blob/master/docs/project-structure.md)). TanStack Router adds a machine-checked rule for the route layer: a `-` prefix excludes a file or folder from the route tree, `route.tsx` lets a route own a directory, and the docs separate "critical" route configuration (search validation, loaders, static data) from the component, which can live elsewhere and read typed route data through `getRouteApi` without importing the route file ([file naming](https://tanstack.com/router/latest/docs/framework/react/routing/file-naming-conventions), [code splitting](https://tanstack.com/router/latest/docs/framework/react/guide/code-splitting)).

The product repositories are evidence of what survives, not of strictness. Jan and Yaak, the two closest stack matches, both use kind-named top folders (`components`, `hooks`, `lib`, `routes`) with a generated route tree, and Jan carries its taxonomy in file-name prefixes inside one flat folder ([Jan](https://github.com/janhq/jan/tree/main/web-app/src), [Yaak](https://github.com/mountain-loop/yaak)). Connectome's existing top folders are already closer to the methodologies than any of those apps are. What the apps do contribute is on the Rust side and at the package edge, covered in the staging section.

**The recommended target is therefore a composite, taken as concepts and named in the owner's words (page, section, component), not in any methodology's vocabulary.** It was chosen over five alternatives, for reasons the sources support to different degrees.

| Alternative | Why it was not chosen | Support |
|---|---|---|
| Feature-Sliced Design adopted whole, checked by Steiger | Steiger is 0.11.1 and its README says "in beta... Some APIs may change"; the features-versus-entities boundary is the one classification critics say people cannot place; its `pages` layer competes with the router's `routes/` directory; its layer names are not the owner's ([Steiger](https://github.com/feature-sliced/steiger)) | Beta status is sourced; the rest is judgement |
| bulletproof-react as written | No section layer; folders named `components`, `hooks`, `utils`, which FSD calls poor names and the owner's rules ban; one lint zone per feature kept by hand | Sourced |
| Atomic Design folders | Sorts UI by size only, has no place for stores, queries or routes, and its author calls it "not rigid dogma" ([Frost](https://bradfrost.com/blog/post/extending-atomic-design/)) | Sourced |
| Kind folders, as the reference apps use | Deterministic but uninformative: a folder grows without bound and nothing separates page from section | Judgement from the trees read |
| Workspace packages with Nx or Turborepo boundaries | The boundary is strong because `exports` is enforced by the resolver, but the documented use is code with a second consumer; Nx's rule works per project, so a one-package app would have to be split before it said anything ([Turborepo](https://turborepo.dev/docs/core-concepts/internal-packages), [Nx](https://nx.dev/docs/features/enforce-module-boundaries)) | Sourced; "wait for a second consumer" is judgement |

On styling, the same pattern holds. Panda CSS 2.0 shipped on 2026-09-29 with a rewritten compiler and removed config options, and it would not style Mantine's own components, so the app would have two recipe homes ([Panda 2.0](https://panda-css.com/blog/panda-css-v2)). Mantine warns that utility CSS makes `data-*` driven styling hard, which rules out Tailwind ([Mantine CSS modules](https://mantine.dev/styles/css-modules/)). vanilla-extract is the only second engine with an official Mantine integration and is the fallback if typed token references become necessary ([Mantine vanilla-extract](https://mantine.dev/styles/vanilla-extract/)). CVA would restore inferred variant types over CSS-module class names, but it is still 0.7.1 and no Mantine page describes the pairing ([cva on npm](https://npmjs.com/package/class-variance-authority)).

### One tree, and a placement rule answered by counting imports

The tree keeps Connectome's current top-level names, adds one (`sections/`), and fixes what each may import. The descriptions of `rrflow/`, `platform/`, `editor/`, `shell/` and `devkit/` are inferred from their names in the brief, not from the code.

```
src/
├─ app/                          composition root: providers, router, theme registration
├─ routes/                       one file per URL; route declarations only
│  ├─ __root.tsx
│  └─ projects/
│     ├─ route.tsx               search schema, loader, staticData; imports its page
│     ├─ $projectId.branches.tsx
│     └─ -branches/              route-private: used by this route and no other
│        ├─ branches.page.tsx
│        ├─ branches.page.recipe.ts
│        ├─ branches.page.module.css
│        └─ branch-compare/
│           └─ branch-compare.section.tsx
├─ sections/                     sections used by 2+ routes that draw on 2+ features
│  └─ project-health/
│     ├─ project-health.section.tsx
│     ├─ project-health.recipe.ts
│     └─ project-health.module.css
├─ features/
│  └─ runtime/                   group folder: holds slices, never code
│     └─ branches/               slice: one subject
│        ├─ index.ts             the only public file; named exports; no `export *`
│        ├─ branches.queries.ts  one query-options factory for the subject
│        ├─ branches.schema.ts   arktype
│        ├─ branches.store.ts
│        ├─ branch-list/
│        │  ├─ branch-list.section.tsx
│        │  ├─ branch-list.recipe.ts
│        │  └─ branch-list.module.css
│        └─ branch-row/
│           ├─ branch-row.tsx
│           ├─ branch-row.recipe.ts
│           └─ branch-row.module.css
├─ shell/                        the app frame: navigation, title bar, panels, generated menu
├─ shared/
│  ├─ ui/<component>/            subject-free components, one folder each, imported by file
│  ├─ layout/                    page and section layout primitives
│  └─ theme/                     tokens, cascade layers, the one createTheme
├─ rrflow/                       engine client and generated contract types
├─ platform/                     generated Tauri bindings and window/OS access
├─ editor/
└─ devkit/
```

Imports run one way: `app` may import anything; `routes` import `sections`, `features`, `shell` and `shared`; `sections` import `features` and `shared`; a feature imports `shared`, `rrflow` and `platform` and never another feature; `shared` imports nothing above it. This is FSD's downward rule and bulletproof-react's flow under local names ([FSD layers](https://feature-sliced.design/docs/reference/layers), [bulletproof-react structure](https://github.com/alan2207/bulletproof-react/blob/master/docs/project-structure.md)). Whether the folder keeps the name `shared`, which the engine-side framework bans, is an owner decision the sources cannot settle.

**The "where does a new file go" rule is four questions, each answered from the import graph and none from taste.** First: does a URL render it? Then it is a route file in `routes/`, named by the router's convention, holding only search validation, loader and static data. Second: how many routes reach it? Zero or one puts it in that route's `-` folder. Third, for anything two or more routes reach: does it import the engine client, the Tauri bindings or a subject schema? If not, it is subject-free and goes in `shared/`. If it draws on one feature it belongs in that feature's slice; if it draws on two or more it goes in `sections/`, because features may not import each other and composition happens above them. Fourth: the suffix states the kind, and the kind is also decided by imports. A `.page.tsx` is the one component a route renders. A `.section.tsx` reads data, meaning it imports a `.queries.ts` or `.store.ts`. A plain `.tsx` component takes props only and imports neither. When a second route starts using a route-private file, the same rule moves it down; when a slice ends up with one consumer, it folds back into that route, which is what FSD's `insignificant-slice` check does ([FSD v2.1 migration](https://feature-sliced.design/docs/guides/migration/from-v2-0)). The counted form of the rule is supported; the import-based definition of section versus component is this report's judgement, adapted from the distinction between "intentionally dumb" components and "smart components" ([Frost, design system ecosystem](https://bradfrost.com/blog/post/the-design-system-ecosystem/)).

Three naming decisions follow. File and folder names are kebab-case, which settles the 182-versus-148 split; bulletproof-react's maintained example uses it and Biome can enforce it, but no source compares the two cases on evidence, so this is a convention choice ([bulletproof-react example](https://github.com/alan2207/bulletproof-react/tree/master/apps/react-vite/src/features/discussions/components)). Role suffixes (`.page`, `.section`, `.recipe`, `.queries`, `.schema`, `.store`) replace kind-named folders; no methodology mandates them, but Signal Desktop's `.node` / `.dom` / `.preload` suffixes are a working precedent for a suffix that declares a kind a linter can check ([Signal Desktop](https://github.com/signalapp/Signal-Desktop/tree/main/ts)). And the 34 flat folders in `features/runtime/` become either slices inside group folders, which hold no code of their own, or route-private folders where only one route uses them ([FSD slices](https://feature-sliced.design/docs/reference/slices-segments)).

The two disagreeing rule sets resolve cleanly, and this part is well supported. Vite's guide says "you should avoid barrel files and import the individual APIs directly"; TanStack Query's maintainer measured a project falling from about 11,000 loaded modules to about 3,500 after removing internal barrels and concluded a barrel makes sense only as a single entry point; bulletproof-react reversed its own barrel advice because of Vite; FSD keeps one index per slice but bans `export *` and any index inside a slice ([Vite performance](https://vite.dev/guide/performance), [TkDodo](https://tkdodo.eu/blog/please-stop-using-barrel-files), [FSD public API](https://feature-sliced.design/docs/reference/public-api)). So: **exactly one `index.ts` per feature slice, with named exports, consumed only from above; no index file anywhere else; relative imports inside a slice; and no feature-to-feature import at all.** The index is only real if a check fails any import that reaches past it.

### Recipes are declared in Mantine's theme, typed by a file beside the CSS

"Recipe" has one stable meaning across Panda, vanilla-extract, CVA and Chakra: base styles, named variants, compound variants and default variants, plus named slots for a multi-part component ([Panda recipes](https://panda-css.com/docs/concepts/recipes), [vanilla-extract recipes](https://vanilla-extract.style/documentation/packages/recipes/)). Connectome can adopt that vocabulary without adopting any of those engines, because Mantine has an equivalent for each part. Base styles are a selector's class in a CSS module. Variants are `[data-variant]` and `[data-size]` attribute selectors. Default variants are `defaultProps` in `Component.extend`. Slots are the Styles API's named inner elements. Mantine states that "CSS modules are the recommended way of styling Mantine components" and that style props are "not recommended... as the primary means of styling" ([Mantine variants and sizes](https://mantine.dev/styles/variants-sizes/), [Styles API](https://mantine.dev/styles/styles-api/), [styles performance](https://mantine.dev/styles/styles-performance/)). These pages were read in their 9.x form; the 9.0 changelog lists no change to these mechanisms, but they were not re-read against the 8.x documentation.

What Mantine does not give is types inferred from the recipe, so the typed half is a file the project owns. Each styled unit gets a `<name>.recipe.ts` that declares its slots, variant names and defaults as a constant, from which the prop types are derived, and a `<name>.module.css` that implements them as attribute selectors. The shape below is this report's own illustration, not a library API.

```ts
// branch-list.recipe.ts
export const branchListRecipe = {
  slots: ['root', 'header', 'body', 'actions'],
  variants: {
    density: ['compact', 'comfortable'],
    emphasis: ['plain', 'raised'],
  },
  defaults: { density: 'comfortable', emphasis: 'plain' },
} as const;
```

The three levels differ only in where the recipe is registered. **At component level**, a Mantine component's recipe is registered once in the single theme file through `Button.extend({ classNames, defaultProps, vars })`, with new variant names added to the component's prop type by module augmentation; an app-owned component joins the same system through Mantine's `factory`, `useProps` and `useStyles`, which give it the same `classNames`, `vars` and theme-default contract as a library component ([Mantine custom components](https://mantine.dev/guides/custom-components/)). **At section level**, a section is an app-owned compound component with named slots such as root, header, body and actions, built the same way, whose variants are layout and density rather than colour. **At page level**, a small set of page shells in `shared/layout/` composes Mantine's layout components, and each route names its shell and variants in `staticData`. TanStack Router types `staticData` app-wide by declaration merging, and a required property there makes every route that omits it a type error, which is how "every page declares its recipe" becomes a compile-time fact; the same required field can carry the menu label, group and audience that a generated menu needs ([static route data](https://tanstack.com/router/latest/docs/framework/react/guide/static-route-data)). No source read names a "page recipe" or a "section recipe"; those two levels are compositions of documented pieces.

Underneath sit tokens and layers. Mantine already exposes theme-level and component-level CSS variables, so the tier Connectome defines itself is the semantic one (surface, text, border, accent), given light and dark values with the PostCSS preset's `light-dark()` and overridden by a `data-*` attribute for density ([Mantine PostCSS preset](https://mantine.dev/styles/postcss-preset/)). Mantine ships a layered build in `@layer mantine`, so a declared order such as `mantine, tokens, layout, components, sections, pages` gives a fixed override order without specificity fights; the names are a project choice ([Mantine styles import](https://mantine.dev/styles/mantine-styles/), [MDN @layer](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/At-rules/@layer)). Because the window's panels resize, container queries on panels fit better than viewport breakpoints, with the documented limit that CSS variables do not work in container conditions ([Mantine responsive](https://mantine.dev/styles/responsive/)). A DTCG token file with a build step is not justified for one app that consumes tokens only as CSS variables; the format reached its first stable version on 2025-10-28 and is there if tokens ever need to leave the app ([DTCG announcement](https://www.w3.org/community/design-tokens/2025/10/28/design-tokens-specification-reaches-first-stable-version/)).

The price of staying Mantine-only is stated plainly: variant names are kept in step by hand between the recipe file and the CSS selectors, compound variants are hand-written combined selectors, and token references in CSS are unchecked strings. A check can close the first gap by comparing each recipe's variant list with the attribute values its CSS module uses. Converting the 31 `*.module.scss` files to plain CSS modules on the PostCSS preset puts them on Mantine's documented path; Mantine's Sass guidance was not read, so that conversion is a judgement. Against today's numbers the end state is zero for the 117 inline `style` uses and for hand-set colour props, with spacing props allowed only on the layout primitives.

### Five tools enforce it, and each replaces prose or a hand-written script

The gate needs no ESLint. Biome covers file content and naming, dependency-cruiser covers the import graph, Knip covers leftovers, the type-checker and the router generator cover routes, and one structure test covers what no maintained tool does.

| Rule | Enforced by | Notes |
|---|---|---|
| At most 400 lines per file | Biome `noExcessiveLinesPerFile` | Available since 2.3.12, so it works on the project's 2.5; replaces the script ([rule](https://biomejs.dev/linter/rules/no-excessive-lines-per-file/)) |
| Kebab-case file names | Biome `useFilenamingConvention` | Files only; no Biome rule for folder names was found ([rule](https://biomejs.dev/linter/rules/use-filenaming-convention/)) |
| No barrels, no `export *` | Biome `noBarrelFile`, `noReExportAll` | Slice `index.ts` exempted by an override ([rules index](https://biomejs.dev/linter/javascript/rules/)) |
| No import cycles | Biome `noImportCycles` | Opt-in, described as "computationally expensive" ([rule](https://biomejs.dev/linter/rules/no-import-cycles/)) |
| Layer direction; no feature-to-feature import; slice reached only through `index.ts`; a component may not import queries or stores | dependency-cruiser `forbidden` rules | Regex paths with capture groups express sibling isolation and suffix rules; replaces the one-way script ([rules reference](https://github.com/sverweij/dependency-cruiser/blob/main/doc/rules-reference.md)) |
| No inline `style`, no colour literals outside the theme | Biome GritQL plugin scoped by `includes` | Suited to content rules, not architecture ([plugins](https://biomejs.dev/linter/plugins/)) |
| Every route declares page recipe and menu data | TypeScript, through required `staticData` | ([static route data](https://tanstack.com/router/latest/docs/framework/react/guide/static-route-data)) |
| Routes and menu are never hand-wired | TanStack Router generator | ([file-based routing](https://tanstack.com/router/latest/docs/framework/react/routing/file-based-routing)) |
| Unused files, exports and dependencies | Knip 6 | Catches the old implementation an agent leaves behind; needs Node 20.19+ ([Knip v6](https://knip.dev/blog/knip-v6)) |
| At most 12 files per folder; folder names; each slice has its required files; the counted placement rule; recipe and CSS agree | One structure test, reading one declaration file | No maintained tool caps files per folder |
| A new unit has the right shape from its first commit | One generator, reading the same declaration | Plop 4.0.5 is the maintained option; a Node script is equal ([Plop](https://www.npmjs.com/package/plop)) |

Three choices in that table are judgement. Layer rules go to dependency-cruiser, not Biome's `noRestrictedImports`, because the Biome rule appears to match the raw specifier string, so a relative import could slip past; this was not confirmed in source ([rule](https://biomejs.dev/linter/rules/no-restricted-imports/)). The structure test stays a project script because ls-lint checks names and required files but not counts, eslint-plugin-project-structure needs ESLint, and ArchUnitTS, which could hold all of it, names Jest, Vitest, Jasmine and Mocha but not Node's built-in runner ([ls-lint](https://github.com/loeffel-io/ls-lint), [ArchUnitTS](https://github.com/LukasNiessen/ArchUnitTS)). And the generator is paired with the checker on purpose: a generator alone enforces nothing, since a file can still be created by hand.

For agents specifically, the evidence is thin and should be read as such. The one measurement found is the ArchUnitTS maintainer's own: agents broke an architecture rule in **6 of 96 tickets without tests and 0 of 96 with them**, self-reported and not replicated ([ArchUnitTS](https://github.com/LukasNiessen/ArchUnitTS)). The practice that follows from it and from practitioner writing is to put the instruction in the failure message, so the agent can repair without a person ([Fowler, harness engineering](https://www.martinfowler.com/articles/harness-engineering.html)). No source addresses an agent weakening a rule by editing its config or adding a suppression; treating the rule files as owner-reviewed paths and counting suppression comments in the gate is this report's suggestion.

### The order: gate, structure, versions, recipes, typed bridge, catalogue

| Stage | Work | What it unblocks |
|---|---|---|
| 1. One rule set | Replace the two disagreeing documents with one, plus one machine-readable declaration of layers, allowed imports, suffixes and caps. Owner decides the `shared` name and kebab-case. | Every check and the generator read this file; agents stop receiving contradictory instructions |
| 2. The gate | Turn on the Biome rules, dependency-cruiser, Knip, the structure test and the generator. Existing violations go in a baseline that may only shrink. Replay each old script's failing cases before retiring it. | All later work can be done by agents without drift; new files are correct from day one |
| 3. Structure sweep | Rename to kebab-case; regroup the 34 flat folders; one `index.ts` per slice and none elsewhere; thin the route files; fold single-route code into `-` folders; split files over the limit. Delete the baseline. | The placement rule is true everywhere, so "copy the neighbour" is a safe instruction |
| 4. Version currency | Tauri CLI, api and crate on one 2.13 line; Vite 5 to 7 to 8; React 18.3 then 19.3; Mantine 8.3.18 then 9; TypeScript 6; arktype 3. | Mantine 9, a current router plugin, one arktype schema for search, forms and responses |
| 5. Recipes | Tokens and layers; component recipes for `shared/ui`; SCSS to CSS modules; section recipes; page shells and required `staticData`; remove inline styles and hand-set colour. | Schema-rendered appearance settings, a generated menu, pages built by choosing a shell |
| 6. Typed bridge | Move commands from `main.rs` to `lib.rs` and `pub` modules; generate TypeScript bindings; fail the gate when generated output differs from the committed file. | No hand-written result types; in-repo Tauri plugins as the unit for app plugins |
| 7. Catalogue | One generated variant matrix per recipe, in light and dark and each density, with screenshot comparison. | Visual regressions become a gate failure; a browsable catalogue |

The gate comes before the moves because the moves are large, mechanical, and will be done by agents; it does not wait on any upgrade, since the Biome rules it needs exist in 2.5. Stages 4 and 6 touch different files from stage 3 and can run beside it.

Stage 4's internal order is forced by published constraints. Vite 5 is unsupported, "All versions before these are no longer supported", and the current router plugin requires Vite 6 or newer; the Vite team advises larger projects to go through `rolldown-vite` on Vite 7 before 8 ([Vite releases](https://vite.dev/releases), [Vite 8](https://vite.dev/blog/announcing-vite8)). Mantine 9 requires React 19.2+, Mantine 8.3 accepts React 19, and the React team's path is 18.3 first for its warnings ([Mantine 9.0.0](https://mantine.dev/changelog/9-0-0/), [React 19 upgrade guide](https://react.dev/blog/2024/04/25/react-19-upgrade-guide)). Mantine 9's `schemaResolver` accepts Standard Schema libraries, and TanStack Router takes an arktype type directly in `validateSearch`, so one arktype definition serves search params and forms with no adapter ([Mantine 8 to 9 guide](https://mantine.dev/guides/8x-to-9x/), [search params](https://tanstack.com/router/latest/docs/framework/react/guide/search-params)). Stopping at TypeScript 6 is a judgement: 7.0 shipped without a programmatic API, and the Tauri reference apps read are on 6 ([TypeScript 7.0](https://devblogs.microsoft.com/typescript/announcing-typescript-7-0/)). Placing Mantine 9 before the recipe sweep is also a judgement: 9 changes default radius, font weight and light-variant colours and renames props at call sites, so doing it first means each component file is opened once and the new defaults are pinned once in the theme.

Stage 6 rests on Tauri's own documentation for the layout and on a release candidate for the generator. Tauri says to leave `main.rs` alone, put code in `lib.rs`, mark module commands `pub`, and register all of them in one `generate_handler!`, because "Only the last call will be used" ([project structure](https://v2.tauri.app/start/project-structure/), [calling Rust](https://v2.tauri.app/develop/calling-rust/)). tauri-specta is the generator the reference apps use, but its 2.x line is still a release candidate (rc.30, 2026-12-09) that needs Tauri 2.13 and has made breaking changes between candidates, including how argument names appear on the wire; it must be pinned exactly, and all of the roughly 60 commands should convert in one pass to avoid a mixed state ([tauri-specta releases](https://github.com/specta-rs/tauri-specta/releases)). ts-rs 12 is the stable alternative if only types are wanted and the wrappers stay hand-written. For the catalogue, Playwright's story-and-gallery component testing with `toHaveScreenshot` adds no second test runner, whereas Storybook 11 tests through Vitest and its support for React 18 and Vite 5 was not verified ([Playwright component testing](https://playwright.dev/docs/test-components), [Storybook Vitest addon](https://storybook.js.org/docs/writing-tests/integrations/vitest-addon)).

### What is evidence and what is judgement

| Recommendation | Standing | Basis |
|---|---|---|
| One-way imports; no feature-to-feature import | Well supported | FSD and bulletproof-react both state it |
| One explicit index per slice, no barrels elsewhere | Well supported | Vite, TkDodo, bulletproof-react and FSD agree |
| Thin route files; route-private code under `-` folders | Supported | Router docs define the mechanisms; "keep routes thin" is not stated in those words |
| Counted placement: stay with the route until a second route needs it | Supported | FSD v2.1 pages-first and its `insignificant-slice` check |
| Section versus component decided by whether it imports data | Judgement | Adapted from Frost's dumb and smart components |
| A top-level `sections/` folder; role suffixes; kebab-case | Judgement | Precedents exist; no source mandates them |
| Mantine-native recipes, no second engine | Supported for components | Mantine documents every mechanism; pages read at 9.x |
| Section and page recipes; page recipe in `staticData` | Judgement | No source names either level; built from documented parts |
| `*.recipe.ts` as the typed declaration | Judgement | Fills the gap Mantine leaves against Panda and vanilla-extract |
| Biome, dependency-cruiser and Knip as the gate | Supported for capability | From each tool's docs; none run on Connectome, no timings |
| Structure test and generator as project scripts | Judgement | No maintained tool covers files-per-folder |
| Gate before moves; Mantine 9 before the recipe sweep | Judgement | Sequencing argument, not a cited practice |
| Vite, React, Mantine upgrade order | Well supported | Peer ranges and makers' upgrade guides |
| tauri-specta for the bridge | Supported with a caveat | De facto standard, still a release candidate |

### Conclusion

The research changes one assumption worth stating: there is no stricter open-source app to copy. The strictness the owner is asking for exists only in methodologies and in checks, and Connectome's current layout already sits nearer to them than the well-known Tauri apps do. That makes the work mostly subtraction and enforcement, not a re-architecture: remove one of two rule sets, remove barrels, remove hand styling, remove hand-written bridge types, and let a gate hold what remains.

The property to protect through every stage is that placement is answered by counting imports. Wherever this plan needed a classification by nature, it replaced it with a question the import graph can answer, because that is where both people and agents drift. The open items that decide how far that holds are small and testable in a day: whether dependency-cruiser reproduces the existing one-way script's failures, whether the Project-domain Biome rules are fast enough on about 580 files to run on every edit, and whether the owner keeps the name `shared`.
