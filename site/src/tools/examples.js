export const examples = {
  flowchart: { name: 'Flowchart', about: 'Steps and decisions, with arrows between them.', source: `flowchart TD
  A[Build] --> B{Tests passed?}
  B -->|Yes| C[Deploy]
  B -->|No| D[Inspect logs]
  D --> E[Fix regression]
  E --> A` },
  sequence: { name: 'Sequence', about: 'Who says what to whom, in order.', source: `sequenceDiagram
  participant You
  participant App
  participant Folder
  You->>App: Type a note
  App->>Folder: Save the file
  Folder-->>App: Saved
  App-->>You: Nothing to say` },
  state: { name: 'State', about: 'What something can be, and what moves it on.', source: `stateDiagram-v2
  [*] --> Build
  Build --> Review: ask
  Review --> Build: changes
  Review --> Deployed: approve
  Deployed --> [*]` },
  class: { name: 'Classes', about: 'Kinds of thing, what they hold and how they relate.', source: `classDiagram
  class Note {
    +title
    +save()
  }
  class Folder
  class DailyNote
  Folder o-- Note : holds
  Note <|-- DailyNote` },
  gantt: { name: 'Gantt', about: 'Work laid out over days or weeks.', source: `gantt
  title API migration
  dateFormat YYYY-MM-DD
  section Before
  Build API      :a1, 2026-03-02, 5d
  Load test    :a2, 2026-03-04, 2d
  section Release
  Deploy          :b1, after a1, 1d
  Check metrics  :b2, after b1, 2d` },
  er: { name: 'Entities', about: 'Records and how they relate.', source: `erDiagram
  FOLDER ||--o{ NOTE : holds
  NOTE ||--o{ TASK : lists
  NOTE }o--o{ TAG : has` },
  mindmap: { name: 'Mind map', about: 'An idea and what grows from it.', source: `mindmap
  root((Search API))
    Storage
      Index
      Cache
    Metrics
      Latency
      Errors
    Jobs
      Indexing
      Backups` },
  pie: { name: 'Pie', about: 'Shares of a whole.', source: `pie title Build time
  "Compile" : 45
  "Tests" : 30
  "Link" : 25` },
};
