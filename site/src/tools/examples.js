export const examples = {
  flowchart: { name: 'Flowchart', about: 'Steps and decisions, with arrows between them.', source: `flowchart TD
  A[Draft] --> B{Is it ready?}
  B -->|Yes| C[Publish]
  B -->|No| D[Read it aloud]
  D --> E[Cut a third]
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
  [*] --> Draft
  Draft --> Review: ask
  Review --> Draft: changes
  Review --> Published: approve
  Published --> [*]` },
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
  title Moving house
  dateFormat YYYY-MM-DD
  section Before
  Pack books      :a1, 2026-03-02, 5d
  Book the van    :a2, 2026-03-04, 2d
  section The day
  Move            :b1, after a1, 1d
  Unpack kitchen  :b2, after b1, 2d` },
  er: { name: 'Entities', about: 'Records and how they relate.', source: `erDiagram
  FOLDER ||--o{ NOTE : holds
  NOTE ||--o{ TASK : lists
  NOTE }o--o{ TAG : has` },
  mindmap: { name: 'Mind map', about: 'An idea and what grows from it.', source: `mindmap
  root((Garden))
    Beds
      Beans
      Chard
    Trees
      Apple
      Plum
    Jobs
      Compost
      Fence` },
  pie: { name: 'Pie', about: 'Shares of a whole.', source: `pie title Where the day went
  "Writing" : 45
  "Meetings" : 30
  "Tea" : 25` },
};
