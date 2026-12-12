# Mermaid test page

Diagrams written in ` ```mermaid ` blocks. Marky draws them (the first one in a session takes a
moment while Mermaid loads); GitHub draws them too, so they need no export. Quick Look shows them as
code. In Marky the source is folded away under **Show code**.

## Flowchart

```mermaid
flowchart LR
  A[Markdown file] --> B{Has a diagram?}
  B -- yes --> C[Load Mermaid]
  B -- no --> D[Show the page]
  C --> E[Draw it as an image]
  E --> D
```

## Sequence diagram

```mermaid
sequenceDiagram
  participant U as User
  participant M as Marky
  participant W as Hidden web view
  U->>M: Open document
  M->>U: Page, diagrams as code
  M->>W: Draw diagrams
  W-->>M: SVG images
  M->>U: Page with diagrams
```

## Class diagram

```mermaid
classDiagram
  class DocumentModel {
    +URL fileURL
    +render()
  }
  class MermaidRenderer {
    +draw(sources)
  }
  DocumentModel --> MermaidRenderer : asks
```

## State diagram

```mermaid
stateDiagram-v2
  [*] --> Code
  Code --> Drawing : Mermaid loaded
  Drawing --> Image : drawn
  Drawing --> Error : can't read it
  Image --> [*]
```

## Gantt chart

```mermaid
gantt
  title Release
  dateFormat YYYY-MM-DD
  section Build
  Mermaid support :done, a1, 2026-12-12, 1d
  Testing         :active, a2, after a1, 1d
  section Ship
  Release         :a3, after a2, 1d
```

## Pie chart

```mermaid
pie title Where the time goes
  "Reading" : 60
  "Writing" : 30
  "Drawing diagrams" : 10
```

## Entity relationship

```mermaid
erDiagram
  CUSTOMER ||--o{ ORDER : places
  ORDER ||--|{ LINE-ITEM : contains
```

## Mind map

```mermaid
mindmap
  root((Marky))
    Viewer
      Tabs
      Sidebar
    Diagrams
      WaveDrom
      Mermaid
```

## Inside a list

- A diagram indented under a list item:

  ```mermaid
  flowchart TD
    X --> Y
  ```

## Broken on purpose

This one has an arrow that goes nowhere, so it should stay as code with a red note above it.

```mermaid
flowchart TD
  A -->
```

## Normal code is unaffected

```js
const unchanged = true;
```
