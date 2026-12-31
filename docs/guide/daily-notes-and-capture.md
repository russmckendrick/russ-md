# Daily notes and capture

Russ.MD keeps one note for each day. You can add to today's note from any app, without opening the window, with a shortcut or an icon in the menu bar.

```mermaid
flowchart LR
    panel["Capture panel<br/>⌃⌥Space"] -- "⌘↩" --> today["Today's note,<br/>under a time heading"]
    panel -- "⌥⌘↩" --> inbox["A new note in Inbox"]
    box["Quick entry box<br/>menu bar icon"] -- "⌘↩" --> choice["Inbox, or today's note,<br/>as chosen in the box"]
```

## The daily note

A daily note is a file called `Daily/2026-12-19.md`, with the date as its name. Its heading is the date written out, such as `# Saturday 19 December 2026`.

The app opens on today's note, with that heading and a **Todo** section under it, or laid out from [a template of your own](writing-notes.md#a-layout-for-daily-notes). The file is made when you first write something, so a day you write nothing on leaves no empty note. A note that is already there is never replaced.

Daily notes keep their date as their file name whatever you change the heading to, so the files always sort by date.

### Moving between days

- Press `⌘T`, click **Today** in the sidebar, or choose **Go → Today**, to show today's note. The note list shows every daily note by its date, newest first, with a divider for each month. See [The order of the list](writing-notes.md#the-order-of-the-list).
- Press `⌥⌘←` for the day before and `⌥⌘→` for the day after. These step one calendar day at a time from the day on the page, whether or not that day has a note. **Go → Previous Day** and **Go → Next Day** do the same.
- Use the arrows above a daily note to step through days. Click the calendar button between them, or press `esc`, to see the day in the [daily calendar](#the-daily-calendar). On a day without a note, click the date between the arrows.

On a day with no note the page says **No note for** that day, with a **Start it** button. Press `↩` or click the button to make it. Nothing is written until you do, so looking back through a week leaves no empty files behind.

A daily note that is there but has nothing in it is left out of the list, so that you see only the days you wrote on. The app never deletes it. While there are any, an eye is beside the **New note** button at the top of the list. Click it to show them, each with **Nothing written yet** under its date, and click it again to hide them. **Show Empty Daily Notes** is also in the menu under the list's name and in the command palette. Today is always in the list, and so is a daily note you have open or have pinned.

If the app is open at midnight, **Today**, the calendar and the shortcuts go by the new date. The note you have open is not changed under you: yesterday's stays open until you ask for today's.

### The daily calendar

The daily calendar shows what you wrote on each day of a month or a week. To open it, click the arrow at the end of **Today** in the sidebar, click the calendar button above a daily note, or choose **Go → Daily Calendar**. In a daily note, `esc` goes to it. The [terminal version](from-a-terminal.md#the-calendars) has it too, and the one of your todos.

It opens on the week until you choose **Month**. The controls are together at the top left: the arrows go to the week or month before and after, and **Today** between them comes back to this one.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../images/days-dark.png">
    <img src="../images/days-light.png" alt="The daily notes as a calendar of the month, with the entries and todos of each day">
  </picture>
</p>

- Each day has the entries of its note and then its todos. Click one to go to it in the note, or click the day to open the note.
- If a day has more than fits, click **4 more**, or whatever the number is, to list it all.
- Point at an entry to read the whole line and its time.
- **Week** gives each day a row with everything written out in full.
- Right-click a day for the menu of its note.

Click **Today** in the sidebar to go back to today's note.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../images/days-week-dark.png">
    <img src="../images/days-week-light.png" alt="A week of daily notes, with each day's entries and their times in full">
  </picture>
</p>

### Entries

Something added to the daily note goes at the end, under a heading that gives the time on the 24-hour clock:

```markdown
## 14:32

Call with Sam: budget approved, start on the 6th.
```

Two entries in the same minute get two headings with the same time. Adding an entry changes nothing already in the note.

### Settings for daily notes

In **Settings → General**:

- **Reopen the last note** is off by default, so the app opens on today's note. Turn it on and the app opens on the note you were last using instead. It falls back to today's note if that note is gone or you have changed your notes folder.
- Under **Daily notes**, **Folder name** is the folder the daily notes live in. It is `Daily` to begin with. A new name does not rename or move the notes already there: they become ordinary notes, and you can move them yourself. The name cannot be empty, start with a full stop, contain `/`, `:`, `#`, `|`, `[` or `]`, or be the name of `Inbox`, `assets` or the assistant's folder. Settings says why when it refuses one.

## Todos

A todo is a line in any of your notes that begins `- [ ]`. Click **Todo** in the sidebar to see all of them. The box at the top adds one to today's note, and so does `⌃⌥A` from any app.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../images/todo-dark.png">
    <img src="../images/todo-light.png" alt="The Todo page, with todos that are overdue, due today and upcoming above the other todos of each note">
  </picture>
</p>

### Due dates

End a todo with `due:` and a day:

| Type | It is due |
|------|-----------|
| `due:today` or `due:tomorrow` | On that day |
| `due:friday` or `due:fri` | On the next one after today |
| `due:next-week` | On Monday |
| `due:2026-12-28` | On that date |

The note keeps the date, so `Call Sam due:friday` is saved as `- [ ] Call Sam due:2026-12-26`. In a note, days are suggested once you have typed `due:`. Choose one, because a word left there is not turned into a date. Dates written by the Tasks plugin for Obsidian, `📅 2026-12-28`, are read too.

On the Todo page, **Overdue**, **Due today** and **Upcoming** come first, soonest at the top, and todos with no day are under their notes as before. Click a todo to go to it in its note. Click its day to change it or take it off, or right-click the todo for both. For one with no day, point at it and click the calendar. **Upcoming** is everything after today, however far off.

### Times and reminders

Add `at:` and a time to a todo that has a day: `Call the landlord due:friday at:15:30`, or `at:3pm`. A todo with a time and no day is given today.

Russ.MD reminds you with macOS notifications:

- Once a day, at 09:00, one notification lists what is due that day and says how much is overdue. Nothing is said on a day with nothing due.
- A todo with a time has a notification of its own then. **Mark as Done** on it ticks the todo, and **Remind Me in 10 Minutes** or **Remind Me in an Hour** puts it off.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../images/todos-dark.png">
    <img src="../images/todos-light.png" alt="The Todos pane in Settings, with the switch for reminders and what can be written in a todo">
  </picture>
</p>

A click on a reminder opens the Todo page. **Settings → Todos** turns reminders off, changes the time of the daily one, gives a todo’s own up to an hour ahead, and has **Try It**, which gives you one to look at. macOS asks once whether Russ.MD may send notifications. If you said no, change it in System Settings → Notifications.

Reminders come only while Russ.MD is running. It goes on running with its window closed, as the menu bar icon shows. If you quit it, what you missed that day is said when you next open it, and what was due on an earlier day is counted as overdue.

### The calendar

Use the buttons at the top right of **Todo** to switch from the list to the calendar. It opens on **Week**, to plan seven days in detail. Choose **Month** for an overview. The arrows, **Today**, **Month** and **Week** are at the top left, as on the daily calendar.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../images/calendar-dark.png">
    <img src="../images/calendar-light.png" alt="The Todo page as a calendar of the month, with todos on the days they are due">
  </picture>
</p>

In **Month**, today's date is highlighted and weekends are shaded. If a title is cut short in a day cell, scroll below the grid to see the full todo with its time and source note.

**Week** gives each day a row, including days with nothing due. A busy day grows to show all its todos.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../images/week-dark.png">
    <img src="../images/week-light.png" alt="Week showing the seven days, times, source notes and unscheduled todos">
  </picture>
</p>

- Drag a todo to another day to change when it is due.
- Click a day to add a todo due then. Type what it is and press `↩`. It goes in today’s note.
- Click a todo to go to it in its note, or right-click it to mark it as done or change its day.
- A repeating todo is shown faintly on the days it will come round again.

Todos with no day are under **Unscheduled** below the calendar. When there are more than seven, expand the list to see every todo and the name of its note. Drag one to a day to give it that day, or drag a todo to the row to take its day off.

### The board

The third button at the top right of **Todo** shows your todos as a board, with a column for each status. **To do** and **Done** are always there, and **Doing** is between them until you choose columns of your own.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../images/board-dark.png">
    <img src="../images/board-light.png" alt="The Todo page as a board, with the columns To do, Doing, Waiting and Done">
  </picture>
</p>

- Drag a todo to another column, or right-click it and choose from **Status**. Dropping it on **Done** ticks it. **Status** is in a todo's menu in the list and on the calendar too.
- Click a todo to go to it in its note, and click its box to tick it.
- **Done** shows its todos while **Show completed** is on.
- In a column, todos with a day come first, soonest at the top.

The column is written in the todo itself, so it stays with your note and any app can read it:

```markdown
- [ ] Write the copy due:2027-01-04 status:doing
```

You can type it too, and the columns are offered after `status:`. A todo with no status is in **To do**.

**Settings → Todos → Columns** names the columns between **To do** and **Done**, with commas between them: `Doing, Waiting, On hold`. The last is written `status:on-hold`. If you rename a column, the todos in it are not changed. They have a column of their own at the end until you move them.

### Showing some of your todos

The menu at the top left of **Todo** says **All todos**. Choose a folder or a tag in it to see only the todos there. The list, the calendar and the board all show the same ones, and Russ.MD remembers your choice.

A tag in a todo is for that todo. A tag elsewhere in the note is for all of its todos.

The number in the sidebar and your reminders still count every todo. If you add a todo that is not among those shown, Russ.MD says so, and **Show All Todos** brings them all back.

### Repeating todos

Add `every:` and how often:

| Type | It comes round |
|------|----------------|
| `every:day` or `every:weekday` | Each day, or Monday to Friday |
| `every:friday` | Each Friday |
| `every:week`, `every:month` or `every:year` | On the same day of the next |
| `every:2-weeks` or `every:3-months` | After that many |

When you tick a repeating todo, Russ.MD writes the next one on the line above, with its new day, and leaves the ticked one as a record:

```markdown
- [ ] Water the plants due:2027-01-01 every:friday
- [x] Water the plants due:2026-12-25 every:friday
```

If you are late, the next day is the first one that has not passed. If you untick the todo, the one that was written goes away again, as long as you have not changed it. You can also click a todo's day on the Todo page and choose **Repeat**, or **Never** to stop it.

This happens when a todo is ticked in Russ.MD, in the terminal or by an assistant. Ticking it in another app does not write the next one.

## The capture panel

Press `⌃⌥Space` in any app. A small panel opens over whatever you are in, in the upper part of the screen your pointer is on. It has a text area and a line along the foot naming the keys. Type, then:

| Press | What happens |
|-------|--------------|
| `⌘↩` | **Add to today**: the text is added to today's note under the time, and the panel closes |
| `⌥⌘↩` | **New note in Inbox**: the text is saved as a new note in the `Inbox` folder, and the panel closes |
| `esc` | **Close**: the panel closes and keeps what you typed |

The panel grows downwards as you type, from two lines to twelve, and then scrolls.

- Text you have not sent is kept when the panel closes, and when you quit the app. It is there the next time you open the panel.
- Pressing `⌃⌥Space` again closes the panel, and so does clicking anywhere outside it. What you typed is kept.
- A new note in `Inbox` holds the text as you typed it, with no heading added. It is named from its first line, as other notes are.
- The address of a video or a web page, typed or pasted on a line of its own, becomes a [card](writing-notes.md#links-as-cards) in the note a moment after you save. A new note in `Inbox` that holds only the address is then named after the video or the page. An address saved as a todo stays as it is.
- Text that is only spaces is not saved anywhere.
- If the text cannot be saved, the panel stays open, says why along its foot, and keeps the text.
- If today's note is the one open in the window, the entry is typed into it at the end and saved at once, and `⌘Z` undoes it like anything else you typed.
- Misspelt words are underlined in the panel, as in the editor, with the same right-click menu.
- If you have not chosen a notes folder yet, the shortcut shows the window with the first-run choice instead.

The second shortcut, `⌃⌥T`, brings the window forward on today's note with the caret at the end, ready to type.

Both shortcuts work while the app is running, with or without its window open. They stop when you quit. You can change either, or turn it off, in [Settings → Shortcuts](#changing-the-shortcuts).

You can open the same panel from **File → Quick Capture**, from the command palette, and from the menu bar icon's menu.

To add text from another app without opening the panel, use its [Share menu](links-and-other-apps.md#the-share-menu) or [the Services menu](links-and-other-apps.md#the-services-menu).

## The menu bar icon

While the app is running, its mark, the outline of a notebook, is in the menu bar, unless you have turned the icon off. It is also the sign that the app is still running after you have closed its window.

Click it to open a quick entry box under the icon. It has:

- A **Title** field. With a title, the note begins with it as its heading and is named after it. Without one, the note is named from its first line.
- The text area.
- A choice of where it goes: **Today’s note**, **Todo**, **Inbox** or **Link**. **Todo** adds each line as a todo in today's note. **Link** saves the first address you type to [Links](saving-links.md), with the other words as its note. With **Today’s note** or **Todo** chosen, the title is not used, and the box shows that by dimming it.
- A checkbox, **Open in Russ.MD after saving**. When it is on, the window comes forward on the note you saved.

The box opens on **Today’s note**, with the checkbox off. To change either, go to **Settings → Quick add**: **Save to** picks where the box opens, and **Open in Russ.MD after saving** picks whether the checkbox starts ticked. What you choose in the box itself applies to that entry only.

The line along the foot says **Add to today**, **Add to today’s todos**, **Save to Inbox** or **Save to Links** for `⌘↩`, and **Close** for `esc`.

- `⌘↩` saves and closes the box, and empties it, title included.
- `esc` closes it and keeps what you typed, title included.
- `↩` in the title moves on to the text.
- Another click on the icon also closes the box.
- The text is the same unsent text as the capture panel's. What you leave in one is there in the other. The panel and the box are never open together: asking for one closes the other and carries the text across.

Right-click the icon, or click it with `⌃` held, for a short menu: **Open Russ.MD**, **Today’s Note**, **Quick Capture**, **Settings…** and **Quit Russ.MD**. **Quick Capture** opens the capture panel.

To hide the icon, turn off **Settings → Shortcuts → Menu bar → Show Russ.MD in the menu bar**. The shortcuts and the panel carry on without it.

## Changing the shortcuts

**Settings → Shortcuts** has a group called **Anywhere on this Mac** with a row for each shortcut: **Quick capture**, which opens the capture panel over any app, and **Show today’s note**, which brings up today's note, ready to type. The first is `⌃⌥Space` and the second `⌃⌥T`.

1. Click the keys shown in a row. They change to **Press keys…**.
2. Press the new shortcut. Press `⌫` instead to turn it off, or `esc` to leave it as it was.
3. **Reset** puts a shortcut back to the one it started with.

A shortcut must include `⌃` or `⌥`, or be a function key, so that it cannot take an ordinary typing key or a standard `⌘` shortcut away from every other app. A key press that cannot be used says why in the row, and the app goes on waiting. Two shortcuts cannot be the same.

Keys are matched by their place on a US keyboard. On another layout, the key that works is the one in the same place.

If macOS will not give a shortcut to the app, because another app has it or a second copy of Russ.MD is running, the row says **In use by another app, or by another copy of Russ.MD**, and so does a message above the note. Choose other keys.

## Opening at login

So that capture is ready from the start, **Settings → General → When Russ.MD opens → Open at login** starts the app when you log in. It is unavailable in a copy that macOS runs from a temporary place, such as a disk image or Downloads, and the row says so. If macOS is waiting for you to allow it, the row says so and a **Login Items…** button opens the right place in System Settings.
