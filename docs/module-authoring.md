# Authoring modules

A module is a pair of declarative files. `module.yaml` tells the Android host how
to recognize screens, extract values and execute flows. `ui.xml` describes the
overlay interface for each screen. The host draws the controls, handles
confirmation and executes steps through accessibility. Modules never run code,
access the network or files, request permissions, inject into the target app or
draw their own interface.

The same protocol is parsed by the Rust core used by the editor and CLI and by
the JVM engine used by the Android host. Keep `api: 1`; the host accepts no other
protocol version.

The structural schema for the YAML file is
[module.schema.json](../schema/module.schema.json) and the XML interface schema is
[ui.xsd](../schema/ui.xsd). The parsers are authoritative for semantic rules
such as references, duplicate ids, state byte limits, terminal steps, action
limits by layout and selector warnings. Unknown fields and elements are errors.

## Files and packaging

The source layout is:

```text
modules/<id>/module.yaml
modules/<id>/ui.xml
modules/<id>/icon.png          optional
```

The optional icon is a PNG image whose width and height are each at most 128
pixels. The host uses it in the module list.

The `.slop` distribution file is a ZIP archive that contains `module.yaml`,
`ui.xml` and optionally `icon.png`. Folders and other entries are rejected on
import. The host validates both source files before showing the import summary.

`module.yaml` and `ui.xml` can each hold at most 262144 characters. In a `.slop`
archive the individual YAML, XML and icon entries are each limited to 262144
bytes, the total uncompressed content is limited to 524288 bytes and the archive
itself is limited to 1048576 bytes.

## Distribution

The host has no network permission and never downloads a URL. Its link action
opens the system browser; the browser downloads the file, and Android hands the
download to the host through the open and share flows. The host shows the import
review and installs only after an explicit tap.

Serve `.slop` files with `Content-Type: application/vnd.slop` and
`Content-Disposition: attachment` so the browser downloads them and offers
帮我 for the download. When a file arrives with a generic MIME type, share it
to 帮我 or select it with 导入文件 in the module section. The host's link field
accepts HTTPS only.

## Metadata

Every metadata field is required and must be a non-empty string except `api`,
`packages` and the optional `home`:

```yaml
id: com.example.slop
name: 示例垃圾应用
version: 1.0.0
api: 1
packages: [com.example.slop]
author: catilgrass
license: MIT
description: 为示例垃圾 App 提供简化覆盖
home: home
```

`id` is globally unique and uses letters, digits, underscores, hyphens and
single dots between segments. Reverse-domain names such as `com.example.slop`
are the recommended style. `packages` lists the foreground Android packages
that the module handles. A module can declare more than one package, although
the usual pattern is one app per module.

`home` names the YAML screen that represents the target app's home page. If it
is omitted, the first screen is used. The host uses it to return to the app home
and to decide when Back should close the overlay. When the host matches the
home screen it clears flow state, so keep the home matchable with empty state.
Entering a flow from home starts on its default selection even if the target app
has a preselected value.

The `license` field is required. State a real open-source license for the module
and any bundled icon.

## Screens

`screens` is an ordered list. The host selects the first screen whose
`whenState` conditions and `match` conditions both hold. Screen ids must be
unique.

```yaml
screens:
  - id: home
    ui: home
    match:
      allTextContains: ["话费余额", "通用流量剩余"]
    data:
      - id: account
        value:
          extract:
            select: { textContains: "****" }
            parse: text
      - id: balance
        value:
          extract:
            select:
              textContains: "元"
              clickable: false
              cardWith: { text: 话费余额 }
            parse: number
    actions:
      - id: topup
        steps:
          - click: { text: 充话费 }

  - id: confirm_pay
    ui: confirm_pay
    whenState: { flow: pay_bill }
    match:
      textContains: "确认缴费"
    actions:
      - id: do_pay
        state: { flow: done }
        steps:
          - click: { text: "确认缴费" }
```

Each screen has these fields:

| Field | Required | Meaning |
| --- | --- | --- |
| `id` | yes | Unique screen identifier. |
| `match` | yes | Conditions that identify the Android screen. |
| `whenState` | no | Flow-state keys and values that must also hold. |
| `ui` | no | Id of the interface screen in `ui.xml`. Omit it when the matched page needs no overlay. |
| `data` | no | Named values extracted from the matched page. |
| `actions` | no | Named action behaviors executed by the host. |

A `ui` reference must select a screen declared in `ui.xml`. Multiple YAML
screens may use the same interface screen with different data and actions.
`data` and `actions` require `ui`; a screen that only hides the overlay needs no
data and no actions.

If the foreground package belongs to an enabled module but no screen matches,
the host shows a small strip that says it does not recognize the page. It does
not replace the page with a full overlay. A matched screen without `ui` also
leaves the page uncovered.

### Match fields

| Field | Meaning |
| --- | --- |
| `text` | A node has exactly this text. |
| `textContains` | A node text contains this substring. |
| `desc` | A node has exactly this description. |
| `descContains` | A node description contains this substring. |
| `viewId` | A node has this full view id or the part after `:` or `/`. |
| `cls` | A node has this simple class name. |
| `clickable` | A node has this clickable flag. |
| `notTextContains` | The page has no node whose text contains this substring. |
| `allTextContains` | The page contains every listed substring. |
| `anyTextContains` | The page contains at least one listed substring. |

Fields other than the two list checks must match the same node. The checks are
combined with AND. A match with only forbidden text produces a warning because
it would accept pages that merely lack that text.

## Selectors

Selectors identify the node for an extraction or a step. Every specified field
must match, so fields are combined with AND. Only visible and enabled nodes are
eligible. The host walks nodes in accessibility-tree preorder.

| Field | Meaning |
| --- | --- |
| `text` | Exact node text. |
| `textContains` | Node text contains the substring. |
| `notTextContains` | Node text does not contain the substring. |
| `desc` | Exact node description. |
| `descContains` | Node description contains the substring. |
| `viewId` | Full view id or the part after `:` or `/`. |
| `cls` | Simple class name. |
| `clickable` | Node clickable flag. |
| `enabled` | Node enabled flag. `enabled: false` never matches and produces a warning. |
| `parent` | The immediate parent also matches this nested selector. |
| `within` | Some ancestor also matches this nested selector. |
| `cardWith` | Some ancestor contains another eligible node that matches this nested selector. |
| `index` | Select the zero-based hit when several nodes match. |

A selector needs a positive matching field. `notTextContains` narrows a selector
but cannot be its only condition. The default index is 0, so an ambiguous
selector takes the first preorder hit. An explicit `index` chooses a later hit,
but a unique selector is still preferred. Nested selectors ignore `index`.

`viewId` matches an exact id or the suffix after a colon or slash. For example,
`viewId: pay` matches `com.example.app:id/pay`. `cls` compares the simple class
name, the part after the final dot.

`cardWith` checks every ancestor of the candidate, including the page root. A
root can contain the named card label, so `cardWith` alone does not prove that
the candidate belongs to that card. Add another narrowing field, or use a
selector that is unique in the fixtures:

```yaml
select:
  textContains: "元"
  clickable: false
  cardWith: { text: 话费余额 }
```

The host's development inspector and the CLI can report selectors that match
more than one node. For the CLI, the audit reads screen fixtures for the
module's packages when it can find them.

Point taps are a last resort. `tap` accepts a selector or `point: [x, y]`;
point taps depend on screen size and produce a parser warning.

## Interface XML

`ui.xml` describes the interface screens. The root is `<ui>` with `<screen>`
children in document order. Each screen has a unique `id` and an optional
`<metrics>` section and optional `<actions>` section.

```xml
<?xml version="1.0" encoding="UTF-8"?>
<ui>
  <screen id="home">
    <header title="中国移动" subtitleRef="account"/>
    <metrics>
      <metric id="balance" label="话费余额" valueRef="balance" unit="元" precision="2" tone="normal"/>
      <metric id="data" label="通用流量剩余" valueRef="data" unit="GB" precision="2" tone="normal">
        <progress currentRef="data" totalRef="data_total"/>
      </metric>
    </metrics>
    <actions layout="list">
      <action id="topup" label="充话费" icon="bolt" style="primary"/>
    </actions>
  </screen>
  <screen id="confirm_pay">
    <header title="电费 50 元" subtitle="交了不能退"/>
    <actions layout="list">
      <action id="do_pay" label="确认交 50 元" icon="confirm" style="danger">
        <confirm title="真的交吗？" body="电费 50 元，交了不能退。" ok="确认交" cancel="先不交"/>
      </action>
    </actions>
  </screen>
</ui>
```

A YAML screen uses `ui: home` to select the `<screen id="home">` interface. The
XML screen's `data` and `action` ids are resolved in the YAML screen that
references it.

### Header

`<header>` is required. Its `title` is required and at most 16 characters. The
`subtitle` is optional and at most 24 characters. Use `subtitleRef` instead of
`subtitle` to show a value from the YAML screen's `data`. A header cannot combine
`subtitle` and `subtitleRef`. Lengths are counted in Unicode code points.
Keep copy terse: one clear title, for example `选择你要做的事`, and a subtitle
only when it prevents a mistake.

### Metric cards

`<metrics>` contains one to four `<metric>` elements. A metric requires `id`,
`label`, `valueRef`, `unit` and `precision`. `valueRef` names a YAML data value;
its label, unit, precision and tone are display choices. `precision` is an
integer from 0 to 2. `tone` is `normal`, `ok`, `warn` or `danger`; the default is
`normal`.

`<progress>` is optional and contains `currentRef` and `totalRef`, both naming
numeric YAML data values. The host draws a progress bar only when both values
resolve to numbers and `total` is greater than zero. A metric whose `valueRef`
does not resolve is omitted; the host does not invent a default.

### Actions

`<actions>` contains one to six `<action>` elements. `layout` is `list`, `grid`
or `pager`; the default is `list`. A list and a pager have at most three
actions; a grid has at most six. A grid is intended for choices such as fixed
top-up amounts. A pager exposes each action as a horizontal function page that
the person swipes between. The host owns columns, sizing and colors. Grid
actions render as compact label tiles and pager actions as full-width label
tiles; list actions show the icon.

Each action requires `id`, `label` and `icon`. `label` is at most 12 characters.
`icon` is one of `phone`, `chat`, `bolt`, `home`, `back`, `close`, `family`,
`confirm` or `help`. `style` is `normal`, `primary` or `danger`; the default is
`normal`. The XML action id must name an action behavior in the YAML screen.

`hue` is optional and is an integer from 0 to 359. It changes only the color
family of the button; the host chooses saturation, lightness and readable text
contrast. Modules cannot set literal colors. `style` still controls emphasis
and the confirmation rules.

`<confirm>` is optional and has four non-empty attributes: `title`, `body`, `ok`
and `cancel`. The host renders this dialog and cannot skip it. A `danger` action
must have a confirm block. An action whose steps contain `openUri` must also have
a confirm block. Use `danger` for payments, deletion and sending.

### Limits and structure

Screens appear in this order: `<header>`, optional `<metrics>`, optional
`<actions>`. Unknown elements, unknown attributes, text content, namespaces,
DOCTYPE declarations and entity declarations are rejected. XML screen ids must
be unique.

## Data and value extraction

Each YAML screen can declare named data values:

```yaml
data:
  - id: account
    value:
      extract:
        select: { textContains: "****" }
        parse: text
  - id: total
    value: 60.0
```

Each data entry requires `id` and `value`. `value` is a literal string, a
number, or an extract source. The XML metric value, progress and subtitle
references use the data id. A data id that is not referenced by the interface
screen produces a parser warning.

An extract source has `select` and `parse`:

```yaml
value:
  extract:
    select:
      textContains: "GB"
      clickable: false
      cardWith: { text: 通用流量剩余 }
    parse: number
```

`select` is a selector. `parse` is `number` or `text`. `number` takes the first
decimal number in the selected node text. `text` returns the trimmed text.
There is no regular expression support. When extraction finds nothing, the
value is omitted.

## Actions and steps

Each YAML screen declares action behaviors:

```yaml
actions:
  - id: topup_50
    state: { flow: topup }
    steps:
      - click: { text: "50 元" }
      - wait: 400
      - waitFor: { text: "确认充值", timeout: 3000 }
```

Each action behavior requires `id`; `steps` and `state` are optional. The action
id must match an XML action in the referenced interface screen. Labels, icons,
styles and confirm blocks live in the XML action. An action behavior that no
interface action uses produces a parser warning.

`steps` is an ordered list of operations. The host runs at most 12 steps for one
action.

| Operation | Argument | Meaning |
| --- | --- | --- |
| `click` | selector | Perform an accessibility click. If the selected node is not clickable, the host walks up to the nearest clickable ancestor. |
| `tap` | selector or `point` | Dispatch a gesture at the node center or at the coordinates. |
| `back` | none | Perform the system back action. |
| `wait` | `ms` | Wait for another screen to settle. The maximum is 5000 ms. |
| `waitFor` | selector and optional `timeout` | Poll until the selector appears. The default timeout is 3000 ms and the maximum is 10000 ms. |
| `scroll` | selector and `direction` | Scroll the selected node or its nearest scrollable ancestor. `direction` is `up` or `down`. |
| `call` | number string | Open the system dialer with the number filled in. The app does not place the call. |
| `openUri` | URI string | Open an `https`, `tel` or `sms` URI with a system intent. |

Steps are written as one-key mappings. `back` also accepts the shorthand string
form:

```yaml
steps:
  - click: { text: "生活缴费" }
  - wait: 400
  - waitFor: { text: "确认缴费", timeout: 3000 }
  - scroll: { text: "更多", direction: down }
  - back
  - call: "13800000000"
```

`waitFor` uses selector fields directly under `waitFor`, plus an optional
`timeout`. `scroll` uses selector fields directly under `scroll`, plus a
required `direction`. Some WebView controls ignore an accessibility click; use
`tap` and wait for a visible result before treating the change as complete. The
China Mobile recharge module selects an amount with a tap and then waits for the
pay button text to show the new amount.

`call` and `openUri` are terminal: they must be the last step, and the host
opens a system screen. `openUri` accepts only the `https`, `tel` and `sms`
schemes. The number in `call` accepts 3 to 32 digits, spaces, `+`, `*`, `#` and
`-`.

An action with an empty `steps` list can still update `state`. The host rerenders
the current screen with that state. This allows one page to switch to another
panel without navigating.

The host runs a guard before each step: a locked device, a secure window, a
password node or a foreground package that is no longer the module's target
stops the action. The host retries a missing application window during a
`waitFor` instead of failing during an activity transition. A visible stop button
and a failure page protect the person using the phone.

## State

`state` on an action is a flat map of string keys to string, number or boolean
values. The host merges it into the current flow state when the action is
chosen. `whenState` on a screen must match the current state.

State is held in memory for the active flow and is cleared when the person
leaves the app, locks the phone or the accessibility service stops. The merged
state for an action is limited to 2048 bytes. Keep state small.

An action that sets a state value no screen requires is harmless. A screen whose
`whenState` key is never written gets a parser warning. A screen whose required
value is never written by any action gets a CLI audit warning.

## Fixtures

Every screen that a module should support needs a screen fixture and an expected
result:

```text
fixtures/<package>/<name>.screen.json
fixtures/<package>/<name>.expected.json
```

The screen file is a captured `ScreenModel`. The expected file has this shape:

```json
{
  "module": "com.example.slop",
  "state": {},
  "render": {
    "matched": "home",
    "view": null
  },
  "acts": []
}
```

`render` is the expected `render(screen, state)` result, including `view: null`
for a transition screen. Each entry in `acts` names an action and the expected
`act(screen, action, state)` result. The JVM engine tests and the Rust core
fixture test read both module source files and compare the same expected files,
so a change in rendered output or planned steps appears in both implementations.

The development inspector on the phone can capture one current screen structure.
Use the sample app or sanitized data. Do not include real personal information in
a fixture.

The CLI uses fixtures for selector audits. Starting at the module directory, it
looks upward for the nearest directory that contains `fixtures/`. It then reads
screen files for each declared package whose matching expected file names the
same module. Without fixtures, only static audit checks run.

## Validation and audit

`slop validate PATH` accepts a module directory or one of its source files:

```sh
slop validate modules/com.example.slop
slop validate modules/com.example.slop/module.yaml
slop validate modules/com.example.slop/ui.xml
```

It reads both source files, prints parser diagnostics, audit warnings and a
module summary, and exits with status 0 for a valid module, 1 for a validation or
I/O failure and 2 for a usage error. Warnings do not change the exit status.

`slop pack PATH [--output FILE]` validates the module and writes a `.slop`
archive containing both source files and the optional icon. The default output
is `<id>.slop` in the current directory. It refuses to overwrite `module.yaml`,
`ui.xml` or `icon.png`. Diagnostics and audit warnings go to stderr, and the
archive path goes to stdout.

The parsers report these warnings without failing:

- a screen `match` has no positive field.
- a `whenState` key is never written by an action.
- a UI screen is not referenced by any YAML screen.
- a data entry or action behavior is not used by its interface screen.
- a selector uses `enabled: false`.
- a selector uses `index` in a nested selector.
- a `tap` uses coordinates instead of a selector.

The audit adds these warnings:

- a selector matches more than one eligible node in a fixture.
- a screen requires a state value that no action writes.
- a later screen is shadowed by an earlier screen for every matching page.

Errors from the parsers block import and packing. These include unknown fields
and XML elements, missing required fields, unsupported `api`, duplicate ids,
missing UI screens, unknown data or action references, invalid XML structure,
DOCTYPE declarations, too many metrics or actions, overlong titles or labels,
more than 12 steps, `danger` without `confirm`, `openUri` without `confirm`,
non-terminal `call` or `openUri`, invalid icon names and state values outside
strings, numbers and booleans.

The [JSON schema](../schema/module.schema.json) and
[XML schema](../schema/ui.xsd) mirror the structural rules. Use an editor with
JSON Schema and XML schema support when writing modules, and run the
formatting-neutral CLI validation before publishing.

## Review checklist

- Both `module.yaml` and `ui.xml` are present and parse together.
- Every UI screen is referenced, and every data and action reference resolves.
- Every dangerous action, payment, deletion or send has a `confirm` block.
- Controls that ignore accessibility clicks use a selector tap and a result
  check.
- Selectors avoid coordinates and reuse no screen-size assumptions.
- The module has at least one fixture and a real-device test record.
- Titles and button labels are plain language for the target person.
- Host icon names are used instead of module-drawn icons for action buttons.
- The module passes `slop validate` without errors.

The shipped [example module](../modules/com.example.slop) and the
[China Mobile module](../modules/com.greenpoint.android.mc10086.activity) are the
working references for the whole format. The China Mobile module targets the
latest app state as of 2026-12-26; later app updates are not adapted yet.
