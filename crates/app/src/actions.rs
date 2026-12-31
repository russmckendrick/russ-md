//! Every user action, as a named GPUI action, so that a click, a menu item, a key binding
//! and (later) the palette all take the same path.

use russmd_core::lang;
use std::path::PathBuf;

use gpui_kit::component::input::{Redo, SelectAll, Undo};
use gpui_kit::{
    Action, App, AppContext, ClipboardItem, KeyBinding, PathPromptOptions, SharedString, Window,
    actions,
};
use russmd_core::access::AccessLevel;
use russmd_core::attachment;
use russmd_core::callout::Callout;
use russmd_core::formatting::Block;
use russmd_core::layout::InfoTab;
use russmd_core::library::SortBy;
use russmd_core::link::{self, Place};
use russmd_core::settings::{
    Collections, EditorStyle, GLASS_DEFAULT, Hotkey, LINE_WIDTH_DEFAULT, NoteFont, SidebarRow,
    TEXT_SIZE_DEFAULT, ThemeSlot, TodoView,
};
use russmd_core::shortcut::Shortcut;
use russmd_core::sketch::Family;
use russmd_core::theme::{Accent, Highlight};
use russmd_core::todo_scope::TodoScope;

use crate::ai_access::{self, Client};
use crate::reminders;
use crate::session::Session;
use crate::workspace;
use crate::{about_window, capture, hotkeys, import_window, main_window, settings_window, updates};

actions!(
    russmd,
    [
        /// Quit the app.
        Quit,
        /// Open the Settings window, or bring it to the front.
        OpenSettings,
        /// Close the Settings window.
        CloseSettings,
        /// Show or hide the choice of notes folder in Settings.
        ChangeNotesFolder,
        /// Show the changes assistants made in the month before the one in Settings, in the
        /// one after it, or in this month.
        PreviousLogMonth,
        NextLogMonth,
        ShowThisLogMonth,
        /// List every change of the day on show there.
        ShowAllOfLogDay,
        /// Put the window's glass back to its default opacity.
        ResetGlass,
        /// Ask for a notes folder with the system's folder panel.
        ChooseNotesFolder,
        /// Show today's daily note, with the daily notes in the list.
        ShowToday,
        /// Show the daily note of the day before the one on the sheet.
        PreviousDay,
        /// Show the daily note of the day after the one on the sheet.
        NextDay,
        /// Give the tag on show another name, or take it out of the notes.
        RenameShownTag,
        RemoveShownTag,
        /// Close the sheet that a tag is renamed or removed in, changing nothing: `esc`.
        CloseTagPanel,
        /// Do what that sheet says.
        ChangeTag,
        /// Add a tag to the open note, or to the selected ones: opens a sheet for its name.
        AddTagToOpenNote,
        /// Close that sheet, adding nothing: `esc`.
        CloseAddTag,
        /// Add the tag it says.
        SaveNewTag,
        /// Choose the next of the tags it offers, or the one before.
        NextTagChoice,
        PreviousTagChoice,
        /// Make links of the places that name the open note: opens a sheet that shows them.
        LinkMentions,
        /// Close that sheet, changing nothing: `esc`.
        CloseMentions,
        /// Make links of the lines that are ticked in it.
        LinkTicked,
        /// Go to its next line, or the one before, the first or the last.
        NextMention,
        PreviousMention,
        FirstMention,
        LastMention,
        /// Tick the line, or take its tick away.
        TickMention,
        /// Tick every line, or none when any is ticked.
        TickAllMentions,
        /// Add the open note to another: opens a sheet that asks for that.
        MergeInto,
        /// Close that sheet, changing nothing: `esc`.
        CloseMerge,
        /// Add the note to the one that is chosen in it.
        MergeIntoChosen,
        /// Choose the next note in it, or the one before.
        NextMergeChoice,
        PreviousMergeChoice,
        /// Move what is selected to a note of its own: opens a sheet that asks for its title.
        MoveToNewNote,
        /// Close that sheet, changing nothing: `esc`.
        CloseNewNoteName,
        /// Move it to a note with the title that is typed.
        MoveSelected,
        /// Give the folder on show an icon and a description.
        CustomiseShownFolder,
        /// Close the panel a folder's icon and description are given in, keeping what the
        /// folder had: `esc` in it.
        CloseFolderPanel,
        /// Keep the icon and the description in the panel.
        SaveFolder,
        /// Choose the icon beside, above or below the one chosen in the panel.
        PreviousFolderIcon,
        NextFolderIcon,
        FolderIconAbove,
        FolderIconBelow,
        /// Choose the colour beside the one chosen in the panel.
        PreviousFolderColour,
        NextFolderColour,
        /// Hide the sidebar, or show it.
        ToggleSidebar,
        /// Hide the note list, or show it.
        ToggleNoteList,
        /// Hide the sidebar and the note list, leaving the sheet alone, or bring back
        /// the ones that were on show.
        ToggleFocusMode,
        /// Show the overlay that tells of the note on the sheet, or put it away.
        ToggleNoteInfo,
        /// Put the overlay away: `esc` in it.
        CloseNoteInfo,
        /// Show the part of the overlay beside the one on show.
        PreviousInfoTab,
        NextInfoTab,
        /// Go to the section of the note before or after the one on show.
        PreviousSection,
        NextSection,
        /// Show the earlier versions of the note on the sheet, in the overlay.
        ShowHistory,
        /// Go from the version being looked at back to the list: `esc` in the overlay.
        BackToVersions,
        /// Look at the version kept before the one being looked at, or after it.
        OlderVersion,
        NewerVersion,
        /// Compare the version with the one after it, or with the note as it is.
        ShowThisChange,
        ShowSinceThen,
        /// Put the note back to what the version holds.
        RestoreVersion,
        /// Copy the version's text.
        CopyVersion,
        /// Show the whole note on the sheet with what differs marked, or go back from
        /// that to the note.
        OpenComparison,
        CloseComparison,
        ComparisonPageUp,
        ComparisonPageDown,
        /// Delete every earlier version of the note on the sheet, after asking.
        ClearNoteHistory,
        /// Compare the two sides of the open note's conflict: the note and the copy that
        /// was kept beside it.
        CompareConflict,
        /// The conflict is settled as the note has it. The copy goes to the Trash.
        KeepThisNote,
        /// Put the copy's text in the note. The copy goes to the Trash.
        UseMyVersion,
        /// Give the sidebar the keyboard, showing it if it is hidden.
        FocusSidebar,
        /// Give the note list the keyboard, showing it if it is hidden.
        FocusNoteList,
        /// Give the note on the sheet the keyboard.
        FocusNote,
        /// Give the keyboard to the column to the right, and from the note to the first:
        /// `⇥` in a column.
        FocusNextColumn,
        /// Give the keyboard to the column to the left: `⇧⇥`.
        FocusPreviousColumn,
        /// Select the row below in the sidebar or the note list.
        SelectNextRow,
        /// Select the row above in the sidebar or the note list.
        SelectPreviousRow,
        /// Select the first row of the sidebar or the note list.
        SelectFirstRow,
        /// Select the last row of the sidebar or the note list.
        SelectLastRow,
        /// Close the selected folder or tag, or go to the one it is in: `←`.
        CloseRow,
        /// Pin the note on the sheet to the top of the note list, or unpin it.
        TogglePinOpenNote,
        /// Make the line the caret is on a task, tick it, or open it again: `⌘L` in the
        /// editor. The read view's own click on a box is `ToggleTask`.
        ToggleTaskAtCaret,
        /// Edit the description of the image or file that is selected in the inline
        /// style: `⇥`.
        DescribeImage,
        /// Show the markdown of the image or file that is selected in the inline style.
        EditImageMarkdown,
        /// Edit the words on the part of a diagram that is selected in the inline style:
        /// `↩`.
        EditDiagramLabel,
        /// Edit the lines inside a class or an entity: its members or its attributes.
        EditDiagramDetails,
        /// Turn a line of a diagram round.
        ReverseDiagramLine,
        /// Move a message, or a branch of a mind map, before the one above it.
        MoveDiagramPartUp,
        /// Move a message, or a branch of a mind map, after the one below it.
        MoveDiagramPartDown,
        /// Take the selected part out of a diagram: `⌫`.
        RemoveDiagramPart,
        /// Show the source of the diagram that is selected, with the drawing under it.
        EditDiagramSource,
        /// Make the selection bold, or take the bold away.
        ToggleBold,
        /// Make the selection italic, or take the italic away.
        ToggleItalic,
        /// Highlight the selection, or take that away.
        ToggleHighlight,
        /// Strike the selection through, or take that away.
        ToggleStrikethrough,
        /// Make the selection code, or words again.
        ToggleCode,
        /// Make the selection a link, or change where the link it is in goes.
        MakeLink,
        /// Take the link off the words that are selected, or that the caret is in.
        RemoveLink,
        /// Go to the next cell of the table the caret is in, adding a row after the last:
        /// `⇥` in a table (the plan, section 3.16).
        NextTableCell,
        /// Go to the cell before: `⇧⇥` in a table.
        PreviousTableCell,
        /// Start a row below the caret's, or leave the table from an empty last row: `↩`
        /// in a table.
        NewTableRow,
        /// Carry a list on to the next line, or end it on an item with nothing in it.
        NextListItem,
        /// Put an empty table on lines of its own after the caret's line.
        InsertTable,
        /// Turn the selected lines of comma or tab separated text into a table.
        ConvertToTable,
        /// Add an empty row above the caret's.
        InsertTableRowAbove,
        /// Add an empty row below the caret's.
        InsertTableRowBelow,
        /// Add an empty column to the left of the caret's.
        InsertTableColumnLeft,
        /// Add an empty column to the right of the caret's.
        InsertTableColumnRight,
        /// Take away the caret's row.
        DeleteTableRow,
        /// Take away the caret's column.
        DeleteTableColumn,
        /// Swap the caret's row with the one above it.
        MoveTableRowUp,
        /// Swap the caret's row with the one below it.
        MoveTableRowDown,
        /// Swap the caret's column with the one to its left.
        MoveTableColumnLeft,
        /// Swap the caret's column with the one to its right.
        MoveTableColumnRight,
        /// Align the caret's column to the left.
        AlignTableColumnLeft,
        /// Centre the caret's column.
        AlignTableColumnCentre,
        /// Align the caret's column to the right.
        AlignTableColumnRight,
        /// Pad every column of the table to its widest cell.
        TidyTable,
        /// Make the daily note for the day on the sheet, which has none, and start writing.
        StartDayNote,
        /// Bring the main window forward on today's note, with the caret at its end.
        BringUpToday,
        /// Open the capture panel, or close it if it is open.
        ToggleCapture,
        /// Add what is in the capture panel to today's note, and close the panel.
        CaptureToToday,
        /// Save what is in the capture panel as a new note in the Inbox, and close the panel.
        CaptureToInbox,
        /// Close the capture panel and keep what was typed for next time.
        CloseCapture,
        /// Close the main window. The app keeps running.
        CloseWindow,
        /// Choose a markdown file to open: File → Open…, `⌘O`.
        OpenMarkdownFile,
        /// File → Open Recent → Clear Menu.
        ClearRecentFiles,
        /// In a file that was changed or moved under unsaved typing: put what is in the
        /// editor into it.
        KeepMyText,
        /// The other answer: take what the file holds.
        UseFileText,
        /// Copy the file from outside the notes folder that is on the sheet into the Inbox.
        AddFileToInbox,
        /// Show the main window, opening it if it was closed.
        ShowMainWindow,
        /// Open the About window, or bring it to the front.
        ShowAbout,
        /// Close the About window.
        CloseAbout,
        /// Look for a newer release now, and say what was found (the plan, section 10).
        CheckForUpdates,
        /// Download the release that was found and put it in place of this copy.
        InstallUpdate,
        /// Quit and open the version that was just put in place.
        RestartToUpdate,
        /// Put the command that updates a Homebrew install on the clipboard.
        CopyUpgradeCommand,
        /// Put the russmd command where a terminal finds it (the plan, section 3.30).
        InstallCommand,
        /// Take that command away again.
        RemoveCommand,
        /// Open the release's page on GitHub, with its notes.
        OpenReleasePage,
        /// Say what the update that was found is, or why it could not be installed, with
        /// what can be done about it: a click on the sidebar's update row.
        ShowUpdate,
        /// Open the website, russ.md, in the browser.
        OpenWebsite,
        /// Give a reminder now, to see one.
        TryReminder,
        /// Open the guide on the website.
        OpenGuide,
        /// Open the guide's page of keyboard shortcuts.
        OpenShortcutsGuide,
        /// Open the guide's page of what to try when something is wrong.
        OpenTroubleshooting,
        /// Open the notes of the latest release.
        OpenReleaseNotes,
        /// Hide the app's windows, as `⌘H` does in every app.
        HideApp,
        /// Hide every other app's windows.
        HideOtherApps,
        /// Show the windows of every app again.
        ShowAllApps,
        /// Put the window in front into the Dock.
        MinimiseWindow,
        /// Make the window in front as big as its contents want, or put it back.
        ZoomWindow,
        /// Give the main window a screen of its own, or bring it back: `⌃⌘F`, and the
        /// green button.
        ToggleFullScreen,
        /// Stop waiting for a new shortcut to be pressed in Settings.
        CancelHotkeyRecording,
        /// List every note.
        ShowAllNotes,
        /// List the notes in the Inbox folder.
        ShowInbox,
        /// Make a new note in the folder on show, or in the Inbox.
        NewNote,
        /// Make a new folder at the top of the notes folder.
        NewFolder,
        /// Move the open note, or the selected ones, to the Trash.
        TrashOpenNote,
        /// Type a new title for the open note, in the note list.
        RenameOpenNote,
        /// Make a copy of the open note, or of the selected ones, beside it.
        DuplicateOpenNote,
        /// Open the menu of the open note, from the button above it.
        ShowNoteMenu,
        /// Open the menu that says what the note list is in order of.
        ShowSortMenu,
        /// Select the note below as well: `⇧↓` in the note list.
        ExtendSelectionDown,
        /// Select the note above as well: `⇧↑`.
        ExtendSelectionUp,
        /// Go back to one selected note, and from one to none: `esc` in the note list. It is
        /// not `DeselectNote`, for the reason given at `BackToDays`.
        SelectOneNote,
        /// Select no note, which leaves the sheet to the view there is without one.
        DeselectNote,
        /// List what is in the Trash.
        ShowTrash,
        /// Show every checkbox item in the notes on one page, the Todo view (the plan,
        /// section 3.14).
        ShowTodo,
        /// Open the menu that says which todos the Todo view shows.
        ShowTodoScopeMenu,
        /// Go to the month or the week before in the Todo view's calendar, the one after, or the one
        /// that has today in it.
        PreviousTodoMonth,
        NextTodoMonth,
        ShowThisTodoMonth,
        ToggleUndatedTodos,
        /// Show the daily notes as a calendar on the sheet (the plan, section 3.2).
        ShowDays,
        /// Leave a daily note for that calendar, unless something over the note is open to
        /// be closed first: `esc`. It is not `ShowDays`, which is in a menu: a menu that
        /// showed `esc` would take the key from everything else in the app.
        BackToDays,
        /// Show the notes of the folder or the tag that is selected as a board, or as their
        /// list alone.
        ToggleBoard,
        /// Leave a note for the board that it is on: `esc`, as `BackToDays` is.
        BackToBoard,
        /// Type the name of a new column of that board.
        NewColumn,
        /// Put that field away.
        CancelColumn,
        /// Go to the month or the week before in that calendar, the one after, or the one
        /// that has today in it.
        PreviousDays,
        NextDays,
        ShowTheseDays,
        /// Show the Links page: the web pages that are saved (the plan, section 3.31).
        ShowLinks,
        /// Open the box that adds a link, over the Links page.
        AddLink,
        /// Open that box with the address on the clipboard in it: `⌘V` on the page.
        PasteLink,
        /// Save what the box says, or show the link that is saved for its address already.
        SaveLink,
        /// Put the box away, saving nothing: `esc`.
        CloseAddLink,
        /// Show how a link is saved from a browser, with a bookmark.
        ShowBookmark,
        /// Put that bookmark on the clipboard.
        CopyBookmark,
        /// Look for links on the page, and stop looking.
        SearchLinks,
        CloseLinkSearch,
        /// Open the menu that says what the links are in order of.
        ShowLinkSortMenu,
        /// Ask each saved address whether its page is still there.
        CheckLinks,
        /// Stop asking.
        StopCheckingLinks,
        /// Go to the link that way.
        LinkLeft,
        LinkRight,
        LinkAbove,
        LinkBelow,
        /// Open the page of the link the keyboard is on: `↩`.
        OpenChosenLink,
        /// Show the details of that link, or put them away: `space`.
        ToggleLinkDetails,
        /// Put the details away: `esc`.
        CloseLinkDetails,
        /// Move that link to the Trash.
        TrashChosenLink,
        /// Read the saved page of the link the keyboard is on in the app, or go back to the
        /// links from it.
        ReadChosenLink,
        /// Ask for the text of the page that is being read again.
        FetchPageText,
        /// Mark the passage that is selected in it, or take the mark off the one the
        /// selection is in.
        HighlightPassage,
        /// Ask the page of the link whose details are shown for its picture again, and for
        /// a title and a description if it has none.
        FetchLinkAgain,
        /// Choose the collection of the link whose details are shown, from a menu.
        ShowLinkCollections,
        /// Choose the collection a link that is being added goes in, from a menu.
        ShowNewLinkCollections,
        /// Show the Explore page: the notes and the links between them (the plan, section
        /// 3.24).
        ShowExplore,
        /// Select the open note in Explore.
        ExploreOpenNote,
        /// On the Explore page, show the map of every note, or go back from it to the
        /// last note.
        ExploreEveryNote,
        /// Zoom into the map on the Explore page, out of it, and back to the whole of it.
        ExploreZoomIn,
        ExploreZoomOut,
        ExploreWholeMap,
        /// Go back to the note before on the Explore page.
        ExploreBack,
        /// Go to the note that is chosen there, or open the one in the middle.
        ExploreGo,
        /// Choose the nearest note that way.
        ExploreLeft,
        ExploreRight,
        ExploreUp,
        ExploreDown,
        /// Add what is typed in the Todo view's field to today's todos.
        AddTodo,
        /// Make a template, and open it to be written.
        NewTemplate,
        /// Put away the panel where a template is chosen.
        CloseTemplates,
        /// Make a template of the open note.
        SaveOpenNoteAsTemplate,
        /// Make a template of the app's own daily note, and use it for the new ones.
        MakeDailyTemplate,
        /// Show the templates in Settings, where they are made, renamed and deleted.
        ManageTemplates,
        /// Offer the ready-made templates again that are not offered any more.
        PutBackTemplates,
        /// Open the quick add box for a todo over whatever app is in front, or close it:
        /// what the quick add shortcut does.
        ToggleTodoCapture,
        /// Open the box that saves a link over whatever app is in front, or close it: what
        /// its shortcut does.
        ToggleLinkCapture,
        /// Add what is in the quick add box to the Todo section of today's note, and
        /// close the box.
        SaveTodoCapture,
        /// Delete everything in the Trash for good, once the user has said so.
        EmptyTrash,
        /// Choose a backup or an export from Bear, and look at what importing it would do.
        ImportFromBear,
        /// Choose the bookmarks a browser or Raindrop exports, and look at what importing
        /// their links would do.
        ImportLinks,
        /// Import what the import window shows.
        StartImport,
        /// List the notes that were imported, in the main window.
        ShowImported,
        /// Close the Import from Bear window.
        CloseImport,
        /// Switch the open note between the edit view and the read view.
        ToggleEditRead,
        ToggleFoldersSection,
        ToggleTagsSection,
        /// Open or close the sidebar's section of kept searches.
        ToggleSearchesSection,
        /// Keep what is searched for in the sidebar: opens the sheet where it is named.
        KeepSearch,
        /// Keep it under the name in that sheet, or close the sheet.
        SaveSearch,
        CloseKeepSearch,
        /// Leave the misspelt word the context menu was opened on alone, in this note,
        /// until the app quits.
        IgnoreSpelling,
        /// Give up naming a note or a folder.
        CancelName,
        /// Put away the enlarged diagram.
        CloseDiagram,
        /// Open the quick entry box under the menu bar icon, or close it: what a click on
        /// the icon does.
        ToggleQuickEntry,
        /// Save what is in the quick entry box to the place chosen in it.
        SaveQuickEntry,
        /// Open the palette: jump to a note by its title, or run a command.
        OpenPalette,
        /// Put the palette away.
        ClosePalette,
        /// Search the text of every note, with the results in the note list.
        SearchNotes,
        /// Leave the search and show the notes again.
        CloseSearch,
        /// Move to the next result of the search.
        NextSearchResult,
        /// Move to the result before.
        PreviousSearchResult,
        /// Find text in the open note.
        FindInNote,
        /// Open the find bar with a field for what goes in the place of what is found.
        ReplaceInNote,
        /// Replace the match the find bar is on, and go to the next.
        ReplaceMatch,
        /// Replace every match in the note.
        ReplaceAllMatches,
        /// Go to the next place the text was found.
        FindNext,
        /// Go to the place before.
        FindPrevious,
        /// Put the find bar away.
        CloseFind,
        /// Follow the wiki link the caret is in.
        FollowLink,
        /// Save the open note as a web page that stands alone (the plan, section 3.7).
        ExportHtml,
        /// Save the open note as a PDF.
        ExportPdf,
        /// Save the open note as a Word document (section 3.40).
        ExportWord,
        /// Print the open note, with the system's print panel.
        PrintNote,
        /// Open the system's Share menu for the open note, or the selected ones.
        ShareOpenNote,
        /// Open the note on the sheet in a window of its own.
        OpenNoteWindow,
        /// Bring the window of the note the sheet is about forward.
        ShowNoteWindow,
        /// Choose images and other files with the system's panel, to add to the note.
        AddImageOrFile,
        /// Ask for the address of an image, to fetch it into `assets/` and link to it.
        AddImageFromUrl,
        /// Paste what was copied as markdown, with its headings, lists, links and pictures.
        PasteWithFormatting,
        /// Put away the bar that asks for an image's address.
        CloseImageBar,
        /// Make the change to an AI client that Settings is showing.
        ConfirmClientChange,
        /// Put away the change to an AI client that Settings is showing, unmade.
        CancelClientChange,
        /// Copy the configuration that lets any other AI client start the server.
        CopyClientSnippet,
        /// Open the note that is handed to every assistant, making it if it is not there.
        OpenAssistantInstructions,
        /// Draw a note's text a point larger: View → Make Text Bigger.
        IncreaseTextSize,
        /// Draw a note's text a point smaller.
        DecreaseTextSize,
        /// Put a note's text back to the size it started at.
        ResetTextSize,
        /// Put the note's column back to the width it started at.
        ResetLineWidth,
        /// Switch between the saved line width and the available sheet width.
        ToggleFullWidth,
        /// Keep the line being written at the middle of the page, or stop.
        ToggleTypewriter,
        /// Fade the paragraphs that are not being written, or stop.
        ToggleDimming,
        /// Fold the heading the caret is under, so that what is under it is not drawn.
        FoldHeading,
        /// Open the folded heading the caret is on.
        UnfoldHeading,
        /// Fold every heading of the note but its title.
        FoldAllHeadings,
        /// Open every heading of the note.
        UnfoldAllHeadings,
        /// Open System Settings at Login Items, where opening at login is allowed.
        OpenLoginItems,
        /// Delete every earlier version of every note, after asking.
        ClearHistory,
        /// Open the folder a theme file is put in, making it if it is not there.
        OpenThemesFolder,
    ]
);

#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetSource(pub russmd_core::settings::SourceSettings);

/// Choose the family a note's body is set in.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetNoteFont {
    pub font: NoteFont,
}

/// Set the size of a note's text, in points.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetTextSize {
    pub points: u8,
}

/// Set how wide the note's column may grow, in points.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetLineWidth {
    pub points: u16,
}

/// Name the folder the daily notes are in.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetDailyFolder {
    pub name: SharedString,
}

/// Open Russ.MD when the user logs in, or stop doing so. The system keeps the list.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetLaunchAtLogin {
    pub on: bool,
}

/// Look for a new release by itself, when the app opens and once a day.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetCheckForUpdates {
    pub on: bool,
}

/// Open on the note that was open when the app was last quit, or on today's.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetReopenLastNote {
    pub on: bool,
}

/// Let AI assistants use the notes folder, or stop (the plan, section 3.10).
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetAiAccess {
    pub on: bool,
}

/// Choose what an assistant can do: read, read and add, or edit.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetAiAccessLevel {
    pub level: AccessLevel,
}

/// Keep a folder from assistants, or stop keeping it from them. The path is inside the
/// notes folder.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetFolderPrivate {
    pub folder: PathBuf,
    pub private: bool,
}

/// Name the folder an assistant puts its own notes in.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetAssistantFolder {
    pub name: SharedString,
}

/// Work out and show the change that sets an AI client up to start the server.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct ConnectClient {
    pub client: Client,
}

/// Work out and show the change that takes the server out of an AI client.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct DisconnectClient {
    pub client: Client,
}

/// Show a note in the main window, from another window. The path is inside the notes
/// folder.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct ShowNote {
    pub note: PathBuf,
}

/// Make a new note in a folder. The path is inside the notes folder.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct NewNoteIn {
    pub folder: PathBuf,
}

/// Make a new note from a template. The paths are inside the notes folder. Without a folder
/// it goes where a new note would.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct NewFromTemplate {
    pub template: PathBuf,
    pub folder: Option<PathBuf>,
}

/// Make a new note with nothing in it, whatever the folder's notes begin from.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct NewEmptyNote {
    pub folder: PathBuf,
}

/// Show the templates to choose what a new note begins from.
#[derive(Clone, Debug, Default, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct ChooseTemplate {
    pub folder: Option<PathBuf>,
}

/// Make a template of a note. The note is not changed.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SaveAsTemplate {
    pub note: PathBuf,
}

/// Write a word that is filled in, such as `{{date}}`, in the template that is open.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct InsertTemplateWord {
    pub word: SharedString,
}

/// Have the new notes of a folder begin from a template, or as empty notes.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetFolderTemplate {
    pub folder: PathBuf,
    pub template: Option<PathBuf>,
}

/// Have new daily notes begin from a template, a path inside the templates folder, or from
/// the app's own layout.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetDailyTemplate {
    pub template: Option<PathBuf>,
}

/// Start typing another name for a template, on its card in Settings.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct RenameTemplate {
    pub template: PathBuf,
}

/// Give a template another name. A ready-made one has a file from then on.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct NameTemplate {
    pub template: PathBuf,
    pub name: SharedString,
}

/// Take a ready-made template, which has no file, out of those that are offered.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct RemoveTemplate {
    pub template: PathBuf,
}

/// Name the folder templates are in.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetTemplatesFolder {
    pub name: SharedString,
}

/// Make a new folder inside another. The path is inside the notes folder.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct NewFolderIn {
    pub parent: PathBuf,
}

/// Move notes to the Trash.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct TrashNotes {
    pub notes: Vec<PathBuf>,
}

/// Open the sheet that adds a tag to these notes.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct AddTagTo {
    pub notes: Vec<PathBuf>,
}

/// Put a tag in the text of these notes, or take it off them.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetNotesTag {
    pub notes: Vec<PathBuf>,
    pub tag: SharedString,
    pub on: bool,
}

/// Make a copy of each of these notes, beside it.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct DuplicateNotes {
    pub notes: Vec<PathBuf>,
}

/// Start typing a new title for a note, in the note list.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct RenameNote {
    pub note: PathBuf,
}

/// Select a note as well as the others, or leave it out: a `⌘`-click in the note list.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct ToggleNoteSelected {
    pub note: PathBuf,
}

/// Select every note from where the selection began to this one: a `⇧`-click.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct ExtendSelection {
    pub note: PathBuf,
}

/// Choose what the note list is in order of. Each list keeps its own.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetNoteSort {
    pub by: SortBy,
}

/// Turn the order of the note list round, or put it back.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetListReversed {
    pub on: bool,
}

/// Show something in the Trash on the sheet. `id` names its entry.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct ShowTrashed {
    pub id: String,
}

/// Put something in the Trash back where it was in the notes folder.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct PutBack {
    pub id: String,
}

/// Delete something in the Trash for good, once the user has said so.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct DeleteNow {
    pub id: String,
}

/// Move notes into a folder. The paths are inside the notes folder; the folder is empty
/// for the top of it.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct MoveNotes {
    pub notes: Vec<PathBuf>,
    pub folder: PathBuf,
}

/// Move a folder, with everything in it, into another. `into` is a path inside the notes
/// folder, empty for the top of it.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct MoveFolder {
    pub folder: PathBuf,
    pub into: PathBuf,
}

/// Start typing a new name for a folder, in the sidebar.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct RenameFolder {
    pub folder: PathBuf,
}

/// Open the panel that gives a folder an icon and a description.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct CustomiseFolder {
    pub folder: PathBuf,
}

/// Choose a colour for the icon in that panel. None is the neutral one.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct ChooseFolderColour {
    pub colour: Option<Accent>,
}

/// Choose the template that new notes in the folder begin from, in that panel. None is an
/// empty note.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct ChooseFolderTemplate {
    pub template: Option<PathBuf>,
}

/// Choose an icon in that panel, by name. None is the plain folder.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct ChooseFolderIcon {
    pub icon: Option<SharedString>,
}

/// Move a folder, with everything in it, to the Trash.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct TrashFolder {
    pub folder: PathBuf,
}

/// Follow a wiki link from the open note: open the note it names, at a heading if it
/// names one, or make the note if there is none.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct OpenWikiLink {
    pub target: String,
    pub heading: Option<String>,
}

/// Open a note the search found, at a matching line. The line is counted from 1 and the
/// match is in bytes from the start of the line; a line of 0 opens the note at its top, or
/// at the file the match is in.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct OpenSearchResult {
    pub note: PathBuf,
    pub line: usize,
    pub start: usize,
    pub end: usize,
    pub file: Option<InShownFile>,
}

/// A match in a file a note shows.
#[derive(Clone, Debug, PartialEq)]
pub struct InShownFile {
    /// The file's path inside the notes folder.
    pub file: PathBuf,
    /// The page, from 1, and where on it the match begins, in bytes of its text.
    pub page: usize,
    pub at: usize,
}

/// Show the open note in the edit view or the read view.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetNoteMode {
    /// None selects the reader.
    pub editor: Option<EditorStyle>,
}

/// Fold or open the heading that begins at `at` in the note: the arrow before it.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct ToggleFold {
    pub at: usize,
}

/// Tick or clear a task in the read view. The range is the task's box, `[ ]` or `[x]`,
/// in the text the read view was given.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct ToggleTask {
    pub start: usize,
    pub end: usize,
}

/// Pin notes to the top of the note list, or unpin them: the menu in the list.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetNotesPinned {
    pub notes: Vec<PathBuf>,
    pub pinned: bool,
}

/// Follow a link in the read view: a web address goes to the browser, a note opens here.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct OpenLink {
    pub address: SharedString,
}

/// Copy the code of a drawn code block.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct CopyCode {
    pub code: SharedString,
}

/// Go to the markdown of a drawn code block, with the caret at the start of its code.
/// `at` is where the block begins in the text the read view draws when `drawn` is set,
/// and where its code begins in the note when it is not.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct EditCode {
    pub at: usize,
    pub drawn: bool,
}

/// Save a drawn diagram as an SVG file, where the save panel says. `source` is its
/// Mermaid text.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SaveDiagram {
    pub source: SharedString,
}

/// Save a copy of an image in the note, where the save panel says. `address` is what the
/// note gives for it.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SaveImage {
    pub address: SharedString,
}

/// Show a diagram from the read view larger, over the window. `source` is its Mermaid text.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct EnlargeDiagram {
    pub source: SharedString,
}

/// Put a small diagram of a kind in the note, to start from.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct InsertDiagram {
    pub family: Family,
}

/// Add a part to the diagram that is selected in the inline style, beside the part of it
/// that is selected if one is. `key` is one of `core::sketch`'s additions.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct AddToDiagram {
    pub key: &'static str,
}

/// Change the shape, the line or the direction of what is selected in a diagram. `key` is
/// one of `core::sketch`'s choices.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct ChooseInDiagram {
    pub key: &'static str,
}

/// Check spelling in the editor, or stop.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetSpellChecking {
    pub on: bool,
}

/// Make the text replacements set in macOS while a note is written, or leave them.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetTextReplacements {
    pub on: bool,
}

/// Export in the theme in use, or in Pro Light whatever the theme (the design document,
/// section 11).
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetExportInCurrentTheme {
    pub on: bool,
}

/// Compare a conflict copy with the note it came from.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct CompareCopy {
    pub copy: PathBuf,
}

/// Search the text in PDFs and images, or stop and delete what was read of them (the plan,
/// section 3.34).
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetSearchFiles {
    pub on: bool,
}

/// Keep earlier versions of notes, or keep no more of them (the plan, section 3.25).
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetKeepHistory {
    pub on: bool,
}

/// How long earlier versions of notes are kept.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetHistoryKeptFor {
    pub kept: russmd_core::settings::KeptFor,
}

/// Where the quick entry box saves to.
pub use russmd_core::settings::QuickEntryDestination as Destination;

/// Choose where the quick entry box saves to, for what is in it now.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetQuickEntryDestination {
    pub to: Destination,
}

/// Choose where the quick entry box saves to when it opens: the Quick add pane in
/// Settings.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetDefaultQuickEntryDestination {
    pub to: Destination,
}

/// Tick an item in the Todo view, or clear it. The item is named by its note, the line
/// its box is on and its text as written, so that a note which has changed since it was
/// listed cannot have the wrong item ticked.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetTodo {
    pub note: PathBuf,
    pub line: usize,
    pub text: SharedString,
    pub done: bool,
}

/// Give an item the Todo view lists a day it is due, or take the one it has away. The item
/// is known as it is for [`SetTodo`].
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetTodoDue {
    pub note: PathBuf,
    pub line: usize,
    pub text: SharedString,
    pub due: Option<russmd_core::dates::Date>,
}

/// Say how often an item of the Todo view comes round, or that it does not.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetTodoRepeat {
    pub note: PathBuf,
    pub line: usize,
    pub text: SharedString,
    pub every: Option<russmd_core::repeat::Every>,
}

/// Remind the user of todos that are due, or do not: the Todos pane in Settings.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetTodoReminders {
    pub on: bool,
}

/// When the day's reminder is given.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetReminderTime {
    pub time: russmd_core::due::Time,
}

/// How many minutes before its time a todo's own reminder is given.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetReminderAhead {
    pub minutes: u16,
}

/// Show the Todo view as a list, a calendar or a board.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetTodoView {
    pub view: russmd_core::settings::TodoView,
}

/// Show the todos of a folder or of a tag in the Todo view, or all of them.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetTodoScope {
    pub scope: russmd_core::todo_scope::TodoScope,
}

/// Put a todo in another column of the board. The item is named as [`SetTodo`] names one.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetTodoColumn {
    pub note: PathBuf,
    pub line: usize,
    pub text: SharedString,
    pub to: russmd_core::board::Column,
}

/// Give notes a status, which is the column of the board that they are in, or take it away.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetNotesStatus {
    pub notes: Vec<PathBuf>,
    pub to: Option<String>,
}

/// Put a column of the board of notes in another place among the ones that are a status.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct PutColumn {
    pub name: String,
    pub to: usize,
}

/// Take a column with no notes in it off that board.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct RemoveColumn {
    pub name: String,
}

/// List all the notes in a column of that board, or only the first of them.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct ToggleWholeLane {
    pub status: Option<String>,
}

/// List all the todos in a column of the board, or only the first of them.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct ToggleWholeColumn {
    pub column: russmd_core::board::Column,
}

/// Name the columns of the board between To do and Done, with commas between them.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetBoardColumns {
    pub names: SharedString,
}

/// Show a week in the Todo view's calendar, or a month.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetTodosByWeek {
    pub on: bool,
}

/// Show a week in the calendar of the daily notes, or a month.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetDaysByWeek {
    pub on: bool,
}

/// Show a daily note at one of its lines: a click on an entry in that calendar.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct ShowDayEntry {
    pub note: PathBuf,
    /// Counted from 1.
    pub line: usize,
}

/// Have All notes list the daily notes too, or leave them out.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetDaysInAllNotes {
    pub on: bool,
}

/// Have the list of the daily notes show the days with nothing written in them, or leave
/// them out.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetShowEmptyDays {
    pub on: bool,
}

/// Begin a todo that is due on a day: a click on it in the Todo view's calendar.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct AddTodoOn {
    pub date: russmd_core::dates::Date,
}

/// Show the items that are done in the Todo view, or hide them.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetShowDoneTodos {
    pub on: bool,
}

/// Whether "Open in Russ.MD after saving" is ticked when the quick entry box opens: the
/// Quick add pane in Settings.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetOpenAfterQuickEntry {
    pub on: bool,
}

/// Open what is in the quick entry box in the main window once it is saved, or do not.
/// It holds for this entry only; Settings says how the box starts.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetOpenAfterSaving {
    pub on: bool,
}

/// Show the app's icon in the menu bar, or take it away.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetMenuBarIcon {
    pub on: bool,
}

/// Use one of the detected first-run locations as the notes folder.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct UseLocation {
    pub folder: PathBuf,
}

/// List the notes in a folder. The path is inside the notes folder.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct ShowFolder {
    pub folder: PathBuf,
}

/// Open or close a folder in the sidebar tree.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct ToggleFolder {
    pub folder: PathBuf,
}

/// Go on from the selected row of the sidebar or the note list, to the column to its right.
/// With `unfold`, a closed folder or tag that has others inside it is opened first.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct OpenRow {
    pub unfold: bool,
}

/// List the notes with a tag, or with a tag nested under it (decision 31). The tag is
/// its name, with or without the `#`, in any case.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct ShowTag {
    pub tag: SharedString,
}

/// Open the sheet that gives a tag another name in every note that has it (decision 46).
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct RenameTag {
    pub tag: SharedString,
}

/// Open the sheet that takes a tag out of every note that has it.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct RemoveTag {
    pub tag: SharedString,
}

/// Open or close a tag in the sidebar's tree of tags, to show the tags nested under it.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct ToggleTag {
    pub tag: SharedString,
}

/// Put away one of the callouts above the note.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct DismissCallout {
    pub id: u64,
}

#[cfg(feature = "driver")]
actions!(
    russmd,
    [
        /// Show one callout of each kind, to check them against the design. Driver builds
        /// only: nothing in the app asks for all four at once.
        ShowSampleCallouts,
        /// Close the main window and, two seconds later, do what the capture shortcut
        /// does. Driver builds only: it shows that the app is still there to answer.
        CloseWindowThenCapture,
        /// Press the menu bar icon as a click on it would. Driver builds only: the driver
        /// cannot click in the menu bar.
        PressMenuBarIcon,
        /// Print the menu bar icon's menu, to be picked from. Driver builds only.
        PrintMenuBarMenu,
        /// Print Open Recent, to be picked from. Driver builds only.
        PrintRecentFiles,
        /// Print the app's menu bar as AppKit holds it: every menu and item, its keys and
        /// whether it is dimmed. Driver builds only: the driver cannot open a menu.
        PrintMenuBar,
        /// Ask each window for its accessibility children, as an assistive program
        /// would. GPUI builds its accessibility tree only once something has asked, so
        /// this is how a run sees the tree, and GPUI's checks on it, without VoiceOver
        /// or any other program being switched on. Driver builds only.
        WakeAccessibility,
        /// Print where macOS has each window's close, minimise and zoom buttons, which
        /// the driver's screenshots leave out. Driver builds only.
        PrintWindowButtons,
        /// Open the window of milestone 9's proof: one paragraph edited through GPUI
        /// Kit's `editor_host`. Driver builds only.
        OpenInlineProof,
        /// Send the proof's window what macOS sends a text view while an input method
        /// composes, and print what the view answers. Driver builds only.
        ComposeInInlineProof,
        /// The same as [`ComposeInInlineProof`], sent to the main window: to the note in
        /// the inline style, or the source editor, whichever has the keyboard. Driver
        /// builds only.
        ComposeInNote,
        /// Write each window's accessibility tree, as GPUI last built it, to the folder
        /// named by `RUSSMD_DRIVER_A11Y_OUT`. Driver builds only.
        PrintAccessibilityTree,
        /// Paste the image file named by `RUSSMD_DRIVER_PASTE` as if its bytes were an
        /// image on the clipboard. Driver builds only: the driver has no clipboard, and a
        /// test run leaves the user's alone.
        PasteDriverImage,
        /// Drop the files named by `RUSSMD_DRIVER_DROP` (separated by `:`) on the note.
        /// Driver builds only: the driver cannot drag a file in from Finder.
        DropDriverFiles,
        /// Answer the addresses named by `RUSSMD_DRIVER_OPEN`, separated by spaces, one
        /// for each press, as if macOS had asked for them. Driver builds only: a build
        /// outside a bundle is not one macOS sends them to.
        OpenDriverAddress,
        /// Ask for the service that adds the words in `RUSSMD_DRIVER_SERVICE` to today's
        /// note, as another app's Services menu would. Driver builds only, for the same
        /// reason.
        AskDriverService,
    ]
);

/// Show a day's daily note: a click on a day in the calendar.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct ShowDay {
    pub date: russmd_core::dates::Date,
}

/// List the changes assistants made on a day, in Settings.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct ShowLogDay {
    pub day: russmd_core::dates::Date,
}

/// Wait for the next keys pressed in Settings and make them a system-wide shortcut.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct RecordHotkey {
    pub hotkey: Hotkey,
}

/// Give a system-wide shortcut new keys, or none to turn it off.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetHotkey {
    pub hotkey: Hotkey,
    pub shortcut: Option<Shortcut>,
}

/// Put a system-wide shortcut back to the one it started with.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct ResetHotkey {
    pub hotkey: Hotkey,
}

/// Show a note. The path is inside the notes folder.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct OpenNote {
    pub note: PathBuf,
}

/// Show a part of the note info overlay.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetInfoTab {
    pub tab: InfoTab,
}

/// Scroll the note on the sheet to one of its sections, counted from the top.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct GoToPlace {
    pub section: usize,
}

/// Look at what a change did to the note, from the version before it. `id` names that
/// version.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct ShowVersion {
    pub id: String,
}

/// Show a note that links to the one on the sheet, at the line the link is on.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct OpenBacklink {
    pub note: PathBuf,
    pub line: usize,
}

/// Open a note in a window of its own. The path is inside the notes folder.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct OpenNoteInWindow {
    pub note: PathBuf,
}

/// Open the system's Share menu for these notes. The paths are inside the notes folder.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct ShareNotes {
    pub notes: Vec<PathBuf>,
}

/// Select a note in Explore. The path is inside the notes folder.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct ExploreNote {
    pub note: PathBuf,
}

/// Make links of the places that name a note and have no link to it: opens a sheet that
/// shows them. The path is inside the notes folder.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct LinkMentionsOf {
    pub note: PathBuf,
}

/// Add a note to another: opens a sheet that asks for that. The path is inside the notes
/// folder.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct MergeNote {
    pub note: PathBuf,
}

/// Choose one of the notes that are offered in it.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct ChooseMergeInto {
    pub nth: usize,
}

/// Move a part of a note to a note of its own: opens a sheet that asks for its title. The
/// text is what the note says, and the range is in bytes of it.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct MoveText {
    pub note: PathBuf,
    pub text: SharedString,
    pub range: std::ops::Range<usize>,
}

/// Tick one of the lines in that sheet, or take its tick away.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct TickMentionAt {
    pub nth: usize,
}

/// Show one folder's notes on the Explore page's map and fade the rest, or show them all
/// again if it is the one on show.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct ExploreFolder {
    pub folder: PathBuf,
}

/// Toggle the list of notes without links.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct ExploreUnlinked {}

/// Put a note's `russmd://` address on the clipboard.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct CopyNoteLink {
    pub note: PathBuf,
}

/// Follow macOS between a light and a dark theme, or keep one theme.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetFollowSystem {
    pub follow: bool,
}

/// Use the app's theme in the terminal version, or one of its own.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetTerminalFollowsApp {
    pub on: bool,
}

/// Show the sidebar beside the note in the terminal version, or not.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetTerminalSidebar {
    pub on: bool,
}

/// Show the list beside the note in the terminal version, or not.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetTerminalList {
    pub on: bool,
}

/// Choose a theme: the one theme, the one for light or for dark when following macOS, or
/// the terminal version's.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetTheme {
    pub slot: ThemeSlot,
    pub theme: SharedString,
}

/// Make the selected lines headings, items of a list or a quotation, or paragraphs again
/// when that is what they are.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct ToggleBlock {
    pub block: Block,
}

/// Make the selected lines a callout, or start an empty one at the caret.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct InsertCallout {
    pub callout: Callout,
}

/// Choose the accent colour for every theme, or `None` for each theme's own.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetAccent {
    pub accent: Option<Accent>,
}

/// Choose the colour of the icon of a row at the top of the sidebar, or with `None` its
/// usual one.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetSidebarColour {
    pub row: SidebarRow,
    pub colour: Option<Accent>,
}

/// Choose the pen that highlighted words are marked with.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetHighlight {
    pub highlight: Highlight,
}

/// Set how opaque the window's glass is, in percent.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetGlass {
    pub percent: u8,
}

/// Search for what a kept search looks for.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct ShowSearch {
    pub words: SharedString,
}

/// Give a kept search another name, in a sheet.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct RenameSearch {
    pub words: SharedString,
}

/// Keep a search no more.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct RemoveSearch {
    pub words: SharedString,
}

/// Say whether an import from Bear makes folders from the notes' tags, or one of links
/// makes collections from their folders.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetImportTagFolders {
    pub on: bool,
}

/// Say whether an import from Bear brings the notes that were archived there.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetImportArchived {
    pub on: bool,
}

/// Show a file or folder in Finder.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct RevealInFinder {
    pub path: PathBuf,
}

/// Open a PDF or a video that a note shows, or show any other file in Finder.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct OpenFile {
    pub path: PathBuf,
    /// The click was on the file's card and not on its button. The inline style selects
    /// the card then, and opens nothing.
    pub whole_card: bool,
}

/// Open one of the files of File → Open Recent.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct OpenRecentFile {
    pub path: PathBuf,
}

/// Open a video on the web, from its card, in the browser.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct OpenClip {
    pub address: SharedString,
    /// As in [`OpenFile`].
    pub whole_card: bool,
}

/// Save the page that a card in a note is of to Links, from what the card says.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SaveCard {
    pub address: SharedString,
    pub title: SharedString,
    /// The words the link has as its own title.
    pub by: SharedString,
    /// The card's picture, by its full path.
    pub picture: Option<PathBuf>,
}

/// Show a saved link on the Links page. The path is inside the notes folder.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct ShowKeptLink {
    pub link: PathBuf,
}

/// Open the page of a saved link in the browser. The path is inside the notes folder.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct OpenSavedLink {
    pub link: PathBuf,
}

/// Read the page of a saved link in the app, from the first of `passage` if there is one.
/// The path is inside the notes folder.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct ReadSavedLink {
    pub link: PathBuf,
    pub passage: Option<SharedString>,
}

/// Ask one saved address whether its page is still there.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct CheckLink {
    pub link: PathBuf,
}

/// Mark a passage of a saved page no more.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct RemoveHighlight {
    pub link: PathBuf,
    pub passage: SharedString,
}

/// Scroll the page that is being read, by hundredths of what is in sight.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct ScrollPage {
    pub by: i32,
}

/// Save the text of a page with its link, or only what its card shows.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetKeepPageText {
    pub on: bool,
}

/// Show the details of a saved link beside the others.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct ShowLinkDetails {
    pub link: PathBuf,
}

/// Put the address of a saved link on the clipboard.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct CopyLinkAddress {
    pub address: SharedString,
}

/// Take a tag from the link whose details are shown, or from the one being added.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct RemoveLinkTag {
    pub tag: SharedString,
}

/// Show the links of one collection, those in none, or every one.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct ShowCollection {
    pub place: Place,
}

/// Make a collection inside the links folder or another collection, and put `link` in it.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct NewCollection {
    pub parent: Option<PathBuf>,
    pub link: Option<PathBuf>,
}

/// Open the box that adds a link, to go in one collection.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct AddLinkTo {
    pub folder: PathBuf,
}

/// Choose where a link that is being added goes. Without a folder, a collection is to be
/// made for it, and its name typed.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetNewLinkFolder {
    pub folder: Option<PathBuf>,
}

/// Choose what the links are in order of.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetLinkSort {
    pub by: link::SortBy,
}

/// Turn the order of the links round, or back.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetLinksReversed {
    pub on: bool,
}

/// Show the links as a list, or as cards.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetLinksAsList {
    pub on: bool,
}

/// Set the size of the cards on the Links page: the least width of one, in points.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetLinkCardSize {
    pub points: u16,
}

/// Choose where the collections of links are shown.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetCollections {
    pub at: Collections,
}

/// Name the folder saved links are in.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetLinksFolder {
    pub name: SharedString,
}

/// Registers the actions that change the app as a whole, and their keys. They are handled
/// here, not in a view, so they work whichever window is in front and whatever has the
/// keyboard focus.
pub fn register(cx: &mut App) {
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.on_action(|_: &OpenSettings, cx| settings_window::open(cx));
    cx.on_action(|_: &CloseSettings, cx| settings_window::close(cx));
    cx.on_action(|_: &ChangeNotesFolder, cx| settings_window::toggle_folder_choice(cx));
    cx.on_action(|_: &PreviousLogMonth, cx| settings_window::log::step(Some(-1), cx));
    cx.on_action(|_: &NextLogMonth, cx| settings_window::log::step(Some(1), cx));
    cx.on_action(|_: &ShowThisLogMonth, cx| settings_window::log::step(None, cx));
    cx.on_action(|action: &ShowLogDay, cx| settings_window::log::show_day(action.day, cx));
    cx.on_action(|_: &ShowAllOfLogDay, cx| settings_window::log::show_all(cx));
    cx.on_action(|action: &UseLocation, cx| {
        settings_window::end_folder_choice(cx);
        Session::use_folder(action.folder.clone(), cx);
    });
    cx.on_action(|_: &ChooseNotesFolder, cx| choose_notes_folder(cx));
    cx.on_action(|action: &SetFollowSystem, cx| {
        let follow = action.follow;
        Session::change(cx, |session| {
            session.settings.follow_system = follow;
            session.theme_override = None;
        });
    });
    cx.on_action(|action: &SetTheme, cx| {
        let action = action.clone();
        Session::change(cx, |session| {
            session.settings.set_theme(action.slot, &action.theme);
            // The terminal's theme says nothing about the app's.
            if action.slot != ThemeSlot::Terminal {
                session.theme_override = None;
            }
        });
    });
    cx.on_action(|action: &SetTerminalSidebar, cx| {
        let on = action.on;
        Session::change(cx, |session| session.settings.terminal_sidebar = on);
    });
    cx.on_action(|action: &SetTerminalList, cx| {
        let on = action.on;
        Session::change(cx, |session| session.settings.terminal_list = on);
    });
    cx.on_action(|action: &SetTerminalFollowsApp, cx| {
        let on = action.on;
        Session::change(cx, |session| session.settings.terminal_follows_app = on);
    });
    cx.on_action(|_: &InstallCommand, cx| crate::terminal_command::install(cx));
    cx.on_action(|_: &RemoveCommand, cx| crate::terminal_command::remove(cx));
    cx.on_action(|_: &OpenThemesFolder, cx| open_themes_folder(cx));
    cx.on_action(|action: &SetAccent, cx| {
        let accent = action.accent;
        Session::change(cx, |session| session.settings.accent = accent);
    });
    cx.on_action(|action: &SetSidebarColour, cx| {
        let (row, colour) = (action.row, action.colour);
        Session::change(cx, |session| {
            session.settings.set_sidebar_colour(row, colour)
        });
    });
    cx.on_action(|action: &SetHighlight, cx| {
        let highlight = action.highlight;
        Session::change(cx, |session| session.settings.highlight = highlight);
        crate::menu_bar::refresh(cx);
    });
    cx.on_action(|action: &SetGlass, cx| set_glass(action.percent, cx));
    cx.on_action(|_: &ResetGlass, cx| set_glass(GLASS_DEFAULT, cx));
    // A PDF or a video opens in the app macOS has for it, and anything else is shown in
    // Finder, for the user to open from there (see `attachment::opens`).
    cx.on_action(|action: &OpenFile, cx| {
        let opens = attachment::opens(&action.path.to_string_lossy());
        if cfg!(feature = "driver") && std::env::var_os("RUSSMD_DRIVER_NO_FINDER").is_some() {
            let verb = if opens { "open" } else { "reveal" };
            eprintln!("russmd: would {verb} {}", action.path.display());
        } else if opens {
            cx.open_with_system(&action.path);
        } else {
            cx.reveal_path(&action.path);
        }
    });
    cx.on_action(|action: &OpenClip, cx| {
        if cfg!(feature = "driver") && std::env::var_os("RUSSMD_DRIVER_NO_FINDER").is_some() {
            eprintln!("russmd: would open {}", action.address);
        } else {
            cx.open_url(&action.address);
        }
    });
    cx.on_action(|action: &RevealInFinder, cx| {
        if cfg!(feature = "driver") && std::env::var_os("RUSSMD_DRIVER_NO_FINDER").is_some() {
            eprintln!("russmd: would reveal {}", action.path.display());
        } else {
            cx.reveal_path(&action.path);
        }
    });
    cx.on_action(|action: &SetSpellChecking, cx| {
        let on = action.on;
        Session::change(cx, |session| session.settings.spell_check = on);
    });
    cx.on_action(|action: &SetTextReplacements, cx| {
        let on = action.on;
        Session::change(cx, |session| session.settings.text_replacements = on);
    });
    cx.on_action(|action: &SetExportInCurrentTheme, cx| {
        let on = action.on;
        Session::change(cx, |session| session.settings.export_in_current_theme = on);
    });
    cx.on_action(|action: &SetSearchFiles, cx| {
        let on = action.on;
        Session::change(cx, |session| session.settings.search_files = on);
        crate::file_text::turned(on, cx);
    });
    cx.on_action(|action: &SetKeepHistory, cx| {
        let on = action.on;
        Session::change(cx, |session| session.settings.keep_history = on);
    });
    cx.on_action(|action: &SetHistoryKeptFor, cx| {
        let kept = action.kept;
        Session::change(cx, |session| {
            session.settings.history_for = kept.id().to_owned();
        });
    });
    cx.on_action(|_: &ClearHistory, cx| crate::versions::ask_to_clear(cx));

    // How a note's text is set (the plan, sections 3.12 and 4). The settings keep each
    // value within its range.
    cx.on_action(|action: &SetSource, cx| {
        Session::change(cx, |session| session.settings.source = action.0);
    });
    cx.on_action(|action: &SetNoteFont, cx| {
        let font = action.font;
        Session::change(cx, |session| session.settings.set_note_font(font));
    });
    cx.on_action(|action: &SetTextSize, cx| set_text_size(|_| action.points, cx));
    cx.on_action(|_: &IncreaseTextSize, cx| set_text_size(|now| now.saturating_add(1), cx));
    cx.on_action(|_: &DecreaseTextSize, cx| set_text_size(|now| now.saturating_sub(1), cx));
    cx.on_action(|_: &ResetTextSize, cx| set_text_size(|_| TEXT_SIZE_DEFAULT, cx));
    cx.on_action(|action: &SetLineWidth, cx| {
        let points = action.points;
        Session::change(cx, |session| session.settings.set_line_width(points));
    });
    cx.on_action(|_: &ToggleFullWidth, cx| {
        Session::change(cx, |session| {
            session.settings.editor_full_width = !session.settings.editor_full_width;
        });
        crate::menu_bar::refresh(cx);
    });
    cx.on_action(|_: &ToggleTypewriter, cx| {
        Session::change(cx, |session| {
            session.settings.typewriter = !session.settings.typewriter;
        });
        crate::menu_bar::refresh(cx);
    });
    cx.on_action(|_: &ToggleDimming, cx| {
        Session::change(cx, |session| {
            session.settings.dim_paragraphs = !session.settings.dim_paragraphs;
        });
        crate::menu_bar::refresh(cx);
    });
    cx.on_action(|_: &ResetLineWidth, cx| {
        Session::change(cx, |session| {
            session.settings.set_line_width(LINE_WIDTH_DEFAULT);
        });
    });

    // The daily note (the plan, section 3.2).
    cx.on_action(|action: &SetDailyFolder, cx| {
        // Checked where it was typed as well, which is where a refusal is explained.
        // Only the setting changes: no folder is renamed and no note is moved.
        let name = action.name.clone();
        Session::change(cx, |session| {
            let _ = session.settings.set_daily_folder(&name);
        });
    });
    cx.on_action(|action: &SetLaunchAtLogin, cx| crate::login_item::set(action.on, cx));
    cx.on_action(|_: &OpenLoginItems, _| crate::login_item::open_system_settings());
    cx.on_action(|action: &SetKeepPageText, cx| {
        let on = action.on;
        Session::change(cx, |session| session.settings.links_keep_text = on);
    });
    cx.on_action(|action: &SetReopenLastNote, cx| {
        let on = action.on;
        Session::change(cx, |session| session.settings.reopen_last_note = on);
    });

    // AI access (the plan, section 3.10). The settings are read by the MCP server each
    // time an assistant asks it for something, so a change here needs nothing more.
    cx.on_action(|action: &SetAiAccess, cx| {
        let on = action.on;
        Session::change(cx, |session| session.settings.ai_access = on);
        if on {
            // The note that tells an assistant how the notes are to be used.
            ai_access::ensure_instructions(cx, |_, _| {});
        }
    });
    cx.on_action(|action: &SetAiAccessLevel, cx| {
        let level = action.level;
        Session::change(cx, |session| session.settings.ai_access_level = level);
    });
    cx.on_action(|action: &SetFolderPrivate, cx| {
        let action = action.clone();
        Session::change(cx, |session| {
            session.settings.set_private(&action.folder, action.private);
        });
    });
    cx.on_action(|action: &SetAssistantFolder, cx| {
        // Checked where it was typed as well, which is where a refusal is explained.
        let Ok(name) = russmd_core::vault::folder_name(&action.name).map(str::to_owned) else {
            return;
        };
        // Only the setting changes. No folder is renamed and no note is made: the pane
        // offers to make the instructions note under the new name, so that the one the
        // user has written under the old name is not quietly replaced by a fresh one.
        Session::change(cx, |session| session.settings.ai_folder = name);
        ai_access::look(false, cx);
    });
    cx.on_action(|action: &ConnectClient, cx| ai_access::propose(action.client, true, cx));
    cx.on_action(|action: &DisconnectClient, cx| ai_access::propose(action.client, false, cx));
    cx.on_action(|_: &ConfirmClientChange, cx| ai_access::confirm(cx));
    cx.on_action(|_: &CancelClientChange, cx| ai_access::cancel(cx));
    cx.on_action(|_: &CopyClientSnippet, cx| ai_access::copy_snippet(cx));
    cx.on_action(|_: &OpenAssistantInstructions, cx| {
        ai_access::ensure_instructions(cx, |note, cx| cx.dispatch_action(&ShowNote { note }));
    });
    cx.on_action(|action: &ShowNote, cx| {
        let note = action.note.clone();
        main_window::show_and(cx, move |workspace, window, cx| {
            workspace.show_note_from_outside(note, window, cx);
        });
    });

    // The daily note and capture (the plan, sections 3.2 and 3.3). The two system-wide
    // shortcuts send the first two; they are handled here because there may be no window.
    cx.on_action(|_: &ToggleCapture, cx| capture::toggle(cx));
    cx.on_action(|_: &ToggleTodoCapture, cx| capture::toggle_todo(cx));
    cx.on_action(|_: &ToggleLinkCapture, cx| capture::link::toggle(cx));
    cx.on_action(|action: &SetShowDoneTodos, cx| {
        let on = action.on;
        Session::change(cx, |session| session.settings.show_done_todos = on);
    });
    cx.on_action(|action: &SetTodoReminders, cx| {
        let on = action.on;
        Session::change(cx, |session| session.settings.todo_reminders = on);
    });
    cx.on_action(|action: &SetReminderTime, cx| {
        let time = russmd_core::due::clock(action.time);
        Session::change(cx, |session| session.settings.todo_reminder_time = time);
    });
    cx.on_action(|action: &SetReminderAhead, cx| {
        let minutes = action.minutes;
        Session::change(cx, |session| session.settings.todo_reminder_ahead = minutes);
    });
    cx.on_action(|action: &SetTodoView, cx| {
        let view = action.view;
        Session::change(cx, |session| session.settings.set_todo_view(view));
        // Chosen in the palette, it may be from another page.
        cx.dispatch_action(&ShowTodo);
    });
    cx.on_action(|action: &SetTodoScope, cx| {
        let scope = action.scope.clone();
        Session::change(cx, |session| session.settings.set_todo_scope(&scope));
        cx.dispatch_action(&ShowTodo);
    });
    cx.on_action(|action: &SetBoardColumns, cx| {
        let names = action.names.clone();
        Session::change(cx, |session| {
            // Settings has said why if they cannot be used.
            let _ = session.settings.set_board_columns(&names);
        });
    });
    cx.on_action(|action: &SetTodosByWeek, cx| {
        let on = action.on;
        Session::change(cx, |session| {
            session.settings.todos_by_week = on;
            session.settings.set_todo_view(TodoView::Calendar);
        });
        cx.dispatch_action(&ShowTodo);
    });
    cx.on_action(|action: &SetDaysByWeek, cx| {
        let on = action.on;
        Session::change(cx, |session| session.settings.days_by_week = on);
        // Chosen in the palette, it may be from another page.
        cx.dispatch_action(&ShowDays);
    });
    cx.on_action(|action: &SetDaysInAllNotes, cx| {
        let on = action.on;
        Session::change(cx, |session| session.settings.days_in_all_notes = on);
    });
    cx.on_action(|action: &SetShowEmptyDays, cx| {
        let on = action.on;
        Session::change(cx, |session| session.settings.show_empty_days = on);
    });
    cx.on_action(|_: &ShowDays, cx| {
        main_window::show_and(cx, |workspace, window, cx| {
            workspace.show_days_page(window, cx);
        });
    });
    cx.on_action(|_: &TryReminder, cx| reminders::try_one(cx));
    // From the menu bar while the main window is closed. With the main window in front
    // its workspace answers first.
    cx.on_action(|_: &ShowTodo, cx| {
        main_window::show_and(cx, |workspace, window, cx| {
            workspace.show_todo_page(window, cx);
        });
    });
    cx.on_action(|_: &ShowLinks, cx| {
        main_window::show_and(cx, |workspace, window, cx| {
            workspace.show_links_page(Place::All, window, cx);
        });
    });
    cx.on_action(|_: &AddLink, cx| {
        main_window::show_and(cx, |workspace, window, cx| {
            workspace.add_link(&AddLink, window, cx);
        });
    });
    // From Settings, whose window has no page of links.
    cx.on_action(|_: &ShowBookmark, cx| {
        main_window::show_and(cx, |workspace, window, cx| {
            workspace.show_bookmark(&ShowBookmark, window, cx);
        });
    });
    // From a card in a note, which may have a window of its own.
    cx.on_action(|action: &SaveCard, cx| {
        let new = link::New {
            address: action.address.to_string(),
            title: action.title.to_string(),
            by: action.by.to_string(),
            picture: action.picture.clone(),
            ..link::New::default()
        };
        let folder = Session::global(cx).settings.places().links.into();
        let saved = crate::keeping::save(new, folder, crate::keeping::Then::Leave, cx);
        cx.spawn(async move |cx| {
            if let Err(why) = saved.await {
                cx.update(|cx| {
                    crate::notices::alert(
                        crate::notices::Level::Warning,
                        lang::commands::the_link_could_not_be_saved(),
                        why,
                        &[],
                        cx,
                        |_, _| {},
                    );
                });
            }
        })
        .detach();
    });
    cx.on_action(|action: &ShowKeptLink, cx| {
        let link = action.link.clone();
        main_window::show_and(cx, move |workspace, window, cx| {
            workspace.show_saved_link(link, window, cx);
        });
    });
    // How the links are shown, and which folder they are in (the plan, section 3.31).
    cx.on_action(|action: &SetLinkSort, cx| {
        let by = action.by;
        Session::change(cx, |session| session.settings.set_links_sort(by));
    });
    cx.on_action(|action: &SetLinksReversed, cx| {
        let on = action.on;
        Session::change(cx, |session| session.settings.links_reversed = on);
    });
    cx.on_action(|action: &SetLinksAsList, cx| {
        let on = action.on;
        Session::change(cx, |session| session.settings.links_as_list = on);
    });
    cx.on_action(|action: &SetLinkCardSize, cx| {
        let points = action.points;
        Session::change(cx, |session| session.settings.links_card_width = points);
    });
    cx.on_action(|action: &SetCollections, cx| {
        let at = action.at;
        Session::change(cx, |session| {
            session.settings.links_collections = at.id().to_owned();
        });
    });
    cx.on_action(|action: &SetLinksFolder, cx| {
        // As with the daily folder: checked where it was typed, and nothing is moved.
        let name = action.name.clone();
        Session::change(cx, |session| {
            let _ = session.settings.set_links_folder(&name);
        });
    });
    cx.on_action(|action: &CopyLinkAddress, cx| {
        if cfg!(feature = "driver") && std::env::var_os("RUSSMD_DRIVER_KEEP_CLIPBOARD").is_some() {
            eprintln!("russmd: copied: {}", action.address);
        } else {
            cx.write_to_clipboard(ClipboardItem::new_string(action.address.to_string()));
        }
    });
    cx.on_action(|_: &ShowExplore, cx| {
        main_window::show_and(cx, |workspace, window, cx| {
            workspace.show_explore(&ShowExplore, window, cx);
        });
    });
    // The menu bar icon (decision 27): its click, and the settings that go with it.
    cx.on_action(|_: &ToggleQuickEntry, cx| capture::toggle_quick_entry(cx));
    cx.on_action(|action: &SetDefaultQuickEntryDestination, cx| {
        let to = action.to;
        Session::change(cx, |session| {
            session.settings.set_quick_entry_destination(to);
        });
    });
    cx.on_action(|action: &SetOpenAfterQuickEntry, cx| {
        let on = action.on;
        Session::change(cx, |session| session.settings.open_after_quick_entry = on);
    });
    cx.on_action(|action: &SetMenuBarIcon, cx| {
        let on = action.on;
        Session::change(cx, |session| session.settings.menu_bar_icon = on);
    });
    // From the Dock's menu, or with no window open: the main window does it.
    cx.on_action(|action: &NewNote, cx| {
        let action = action.clone();
        main_window::show_and(cx, move |workspace, window, cx| {
            workspace.new_note(&action, window, cx);
        });
    });
    cx.on_action(|action: &NewFromTemplate, cx| {
        let action = action.clone();
        main_window::show_and(cx, move |workspace, window, cx| {
            workspace.new_from_template(&action, window, cx);
        });
    });
    cx.on_action(|action: &ChooseTemplate, cx| {
        let action = action.clone();
        main_window::show_and(cx, move |workspace, window, cx| {
            workspace.choose_template(&action, window, cx);
        });
    });
    cx.on_action(|action: &NewTemplate, cx| {
        let action = action.clone();
        main_window::show_and(cx, move |workspace, window, cx| {
            workspace.new_template(&action, window, cx);
        });
    });
    cx.on_action(|action: &MakeDailyTemplate, cx| {
        let action = action.clone();
        main_window::show_and(cx, move |workspace, window, cx| {
            workspace.make_daily_template(&action, window, cx);
        });
    });
    cx.on_action(|action: &SetDailyTemplate, cx| {
        let template = action.template.clone();
        Session::change(cx, |session| session.settings.daily_template = template);
    });
    // Templates are managed in Settings (decision 94). What is done to one there is done by
    // the workspace, which is not brought forward for it.
    cx.on_action(|_: &ManageTemplates, cx| settings_window::open_templates(cx));
    cx.on_action(|action: &NameTemplate, cx| {
        let action = action.clone();
        main_window::and_stay(cx, move |workspace, window, cx| {
            workspace.name_template(&action, window, cx);
        });
    });
    cx.on_action(|action: &DuplicateNotes, cx| {
        let action = action.clone();
        main_window::and_stay(cx, move |workspace, window, cx| {
            workspace.duplicate_notes(&action, window, cx);
        });
    });
    cx.on_action(|action: &TrashNotes, cx| {
        let action = action.clone();
        main_window::and_stay(cx, move |workspace, window, cx| {
            workspace.trash_notes(&action, window, cx);
        });
    });
    cx.on_action(|action: &SetFolderTemplate, cx| {
        let action = action.clone();
        main_window::and_stay(cx, move |workspace, window, cx| {
            workspace.set_folder_template(&action, window, cx);
        });
    });
    cx.on_action(|action: &RemoveTemplate, cx| {
        let action = action.clone();
        main_window::and_stay(cx, move |workspace, window, cx| {
            workspace.remove_template(&action, window, cx);
        });
    });
    cx.on_action(|_: &PutBackTemplates, cx| {
        main_window::and_stay(cx, |workspace, _, cx| workspace.put_back_templates(cx));
    });
    cx.on_action(|action: &SetTemplatesFolder, cx| {
        // As with the daily folder: checked where it was typed, and nothing is moved.
        let name = action.name.clone();
        Session::change(cx, |session| {
            let _ = session.settings.set_templates_folder(&name);
        });
    });
    cx.on_action(|_: &BringUpToday, cx| {
        main_window::show_and(cx, |workspace, window, cx| {
            workspace.bring_up_today(window, cx);
        });
    });
    // From the menu bar while the main window is closed, or from another window. With
    // the main window in front its workspace answers first.
    cx.on_action(|_: &ShowToday, cx| {
        main_window::show_and(cx, |workspace, window, cx| {
            workspace.show_today_note(window, cx);
        });
    });
    cx.on_action(|_: &ShowMainWindow, cx| main_window::show(cx));
    // What every app's own menu and Window menu have (the plan, section 3.9).
    cx.on_action(|_: &ShowAbout, cx| about_window::open(cx));
    cx.on_action(|_: &CloseAbout, cx| about_window::close(cx));

    // Updates (the plan, section 10).
    cx.on_action(|_: &CheckForUpdates, cx| updates::check(true, cx));
    cx.on_action(|_: &InstallUpdate, cx| updates::install(cx));
    cx.on_action(|_: &RestartToUpdate, cx| updates::restart(cx));
    cx.on_action(|_: &CopyUpgradeCommand, cx| updates::copy_command(cx));
    cx.on_action(|_: &OpenReleasePage, cx| updates::open_release_page(cx));
    cx.on_action(|_: &ShowUpdate, cx| crate::update_notices::show(cx));
    cx.on_action(|action: &SetCheckForUpdates, cx| {
        let on = action.on;
        Session::change(cx, |session| session.settings.check_for_updates = on);
    });
    cx.on_action(|_: &ImportFromBear, cx| import_window::choose(import_window::From::Bear, cx));
    cx.on_action(|_: &ImportLinks, cx| import_window::choose(import_window::From::Links, cx));
    cx.on_action(|_: &CloseImport, cx| import_window::close(cx));
    cx.on_action(|_: &OpenWebsite, cx| cx.open_url(about_window::WEBSITE));
    cx.on_action(|_: &OpenGuide, cx| open_page("guide", cx));
    cx.on_action(|_: &OpenShortcutsGuide, cx| open_page("guide/keyboard-shortcuts", cx));
    cx.on_action(|_: &OpenTroubleshooting, cx| open_page("guide/troubleshooting", cx));
    cx.on_action(|_: &OpenReleaseNotes, cx| {
        cx.open_url("https://github.com/russmckendrick/russ-md/releases/latest");
    });
    cx.on_action(|_: &HideApp, cx| cx.hide());
    cx.on_action(|_: &HideOtherApps, cx| cx.hide_other_apps());
    cx.on_action(|_: &ShowAllApps, cx| cx.unhide_other_apps());
    cx.on_action(|_: &MinimiseWindow, cx| {
        with_window_in_front(cx, |window| window.minimize_window());
    });
    cx.on_action(|_: &ZoomWindow, cx| with_window_in_front(cx, |window| window.zoom_window()));
    // From the menu bar. `⌘W` reaches each window as that window's own action.
    cx.on_action(|_: &CloseWindow, cx| {
        if settings_window::is_in_front(cx) {
            settings_window::close(cx);
        } else if about_window::is_in_front(cx) {
            about_window::close(cx);
        } else if import_window::is_in_front(cx) {
            import_window::close(cx);
        } else {
            main_window::close(cx);
        }
    });
    cx.on_action(|_: &OpenMarkdownFile, cx| choose_markdown_file(cx));
    cx.on_action(|action: &OpenRecentFile, cx| {
        crate::opening::files(vec![action.path.clone()], cx);
    });
    cx.on_action(|_: &ClearRecentFiles, cx| crate::recent::clear(cx));
    cx.on_action(|action: &RecordHotkey, cx| {
        settings_window::record_hotkey(Some(action.hotkey), cx);
    });
    cx.on_action(|_: &CancelHotkeyRecording, cx| settings_window::record_hotkey(None, cx));
    cx.on_action(|action: &SetHotkey, cx| {
        set_hotkey(action.hotkey, action.shortcut.clone(), cx);
    });
    cx.on_action(|action: &ResetHotkey, cx| {
        set_hotkey(
            action.hotkey,
            Shortcut::parse(action.hotkey.default_shortcut()),
            cx,
        );
    });

    cx.bind_keys([
        KeyBinding::new("cmd-t", ShowToday, Some(workspace::KEY_CONTEXT)),
        KeyBinding::new("cmd-alt-left", PreviousDay, Some(workspace::KEY_CONTEXT)),
        KeyBinding::new("cmd-alt-right", NextDay, Some(workspace::KEY_CONTEXT)),
        KeyBinding::new("cmd-w", CloseWindow, Some(workspace::KEY_CONTEXT)),
        // On a day with no note, where nothing else has the keyboard.
        KeyBinding::new("enter", StartDayNote, Some(workspace::EMPTY_DAY_CONTEXT)),
        // From a daily note. What is in the window has its own uses for the key, and they
        // come first: the editor, the list with several notes selected, a panel.
        KeyBinding::new("escape", BackToDays, Some(workspace::DAY_CONTEXT)),
        KeyBinding::new("escape", BackToBoard, Some(workspace::OVER_BOARD_CONTEXT)),
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("cmd-o", OpenMarkdownFile, None),
        KeyBinding::new("cmd-h", HideApp, None),
        KeyBinding::new("cmd-alt-h", HideOtherApps, None),
        KeyBinding::new("cmd-m", MinimiseWindow, None),
        KeyBinding::new("ctrl-cmd-f", ToggleFullScreen, None),
        KeyBinding::new("cmd-,", OpenSettings, None),
        KeyBinding::new("cmd-w", CloseSettings, Some(settings_window::KEY_CONTEXT)),
        KeyBinding::new("cmd-w", CloseAbout, Some(about_window::KEY_CONTEXT)),
        KeyBinding::new("escape", CloseAbout, Some(about_window::KEY_CONTEXT)),
        KeyBinding::new("cmd-w", CloseImport, Some(import_window::KEY_CONTEXT)),
        KeyBinding::new("escape", CloseImport, Some(import_window::KEY_CONTEXT)),
        KeyBinding::new("enter", StartImport, Some(import_window::KEY_CONTEXT)),
        // The plan, section 3.8. They belong to the main window; in the editor, the
        // editor's own keys come first, so ⌘⌫ there deletes to the start of the line.
        KeyBinding::new("cmd-n", NewNote, Some(workspace::KEY_CONTEXT)),
        KeyBinding::new("cmd-shift-n", NewFolder, Some(workspace::KEY_CONTEXT)),
        KeyBinding::new(
            "cmd-alt-n",
            ChooseTemplate::default(),
            Some(workspace::KEY_CONTEXT),
        ),
        KeyBinding::new("escape", CloseTemplates, Some(workspace::TEMPLATES_CONTEXT)),
        KeyBinding::new("cmd-e", ToggleEditRead, Some(workspace::KEY_CONTEXT)),
        KeyBinding::new("cmd-backspace", TrashOpenNote, Some(workspace::KEY_CONTEXT)),
        KeyBinding::new(
            "escape",
            CloseFolderPanel,
            Some(workspace::FOLDER_PANEL_CONTEXT),
        ),
        KeyBinding::new("enter", SaveFolder, Some(workspace::FOLDER_PANEL_CONTEXT)),
        KeyBinding::new("escape", CloseTagPanel, Some(workspace::TAG_PANEL_CONTEXT)),
        KeyBinding::new("enter", ChangeTag, Some(workspace::TAG_PANEL_CONTEXT)),
        KeyBinding::new(
            "escape",
            CloseKeepSearch,
            Some(workspace::KEEP_SEARCH_CONTEXT),
        ),
        KeyBinding::new("enter", SaveSearch, Some(workspace::KEEP_SEARCH_CONTEXT)),
        KeyBinding::new("escape", CloseAddTag, Some(workspace::ADD_TAG_CONTEXT)),
        KeyBinding::new("enter", SaveNewTag, Some(workspace::ADD_TAG_CONTEXT)),
        KeyBinding::new("down", NextTagChoice, Some(workspace::ADD_TAG_KEYS)),
        KeyBinding::new("up", PreviousTagChoice, Some(workspace::ADD_TAG_KEYS)),
        KeyBinding::new("escape", CloseMentions, Some(workspace::MENTIONS_CONTEXT)),
        KeyBinding::new("enter", LinkTicked, Some(workspace::MENTIONS_CONTEXT)),
        KeyBinding::new("down", NextMention, Some(workspace::MENTIONS_CONTEXT)),
        KeyBinding::new("up", PreviousMention, Some(workspace::MENTIONS_CONTEXT)),
        KeyBinding::new("home", FirstMention, Some(workspace::MENTIONS_CONTEXT)),
        KeyBinding::new("end", LastMention, Some(workspace::MENTIONS_CONTEXT)),
        KeyBinding::new("alt-up", FirstMention, Some(workspace::MENTIONS_CONTEXT)),
        KeyBinding::new("alt-down", LastMention, Some(workspace::MENTIONS_CONTEXT)),
        KeyBinding::new("space", TickMention, Some(workspace::MENTIONS_CONTEXT)),
        KeyBinding::new("cmd-a", TickAllMentions, Some(workspace::MENTIONS_CONTEXT)),
        KeyBinding::new("escape", CloseMerge, Some(workspace::MERGE_CONTEXT)),
        KeyBinding::new("enter", MergeIntoChosen, Some(workspace::MERGE_CONTEXT)),
        KeyBinding::new("down", NextMergeChoice, Some(workspace::MERGE_KEYS)),
        KeyBinding::new("up", PreviousMergeChoice, Some(workspace::MERGE_KEYS)),
        KeyBinding::new(
            "escape",
            CloseNewNoteName,
            Some(workspace::NEW_NOTE_NAME_CONTEXT),
        ),
        KeyBinding::new(
            "enter",
            MoveSelected,
            Some(workspace::NEW_NOTE_NAME_CONTEXT),
        ),
        KeyBinding::new(
            "left",
            PreviousFolderIcon,
            Some(workspace::FOLDER_ICONS_CONTEXT),
        ),
        KeyBinding::new(
            "right",
            NextFolderIcon,
            Some(workspace::FOLDER_ICONS_CONTEXT),
        ),
        KeyBinding::new(
            "left",
            PreviousFolderColour,
            Some(workspace::FOLDER_COLOURS_CONTEXT),
        ),
        KeyBinding::new(
            "right",
            NextFolderColour,
            Some(workspace::FOLDER_COLOURS_CONTEXT),
        ),
        KeyBinding::new("up", FolderIconAbove, Some(workspace::FOLDER_ICONS_CONTEXT)),
        KeyBinding::new(
            "down",
            FolderIconBelow,
            Some(workspace::FOLDER_ICONS_CONTEXT),
        ),
        KeyBinding::new("escape", CloseDiagram, Some(workspace::DIAGRAM_CONTEXT)),
        // Milestone 5: finding. In the editor ⌘F and ⇧⌘F are GPUI Kit's own keys for its
        // search panel; the editor is not given one, so it passes them up and the window
        // answers them the same way (see `Workspace::render`).
        KeyBinding::new("cmd-k", OpenPalette, Some(workspace::KEY_CONTEXT)),
        // Milestone 8: the columns.
        KeyBinding::new("cmd-l", ToggleTaskAtCaret, Some(workspace::KEY_CONTEXT)),
        KeyBinding::new("cmd-b", ToggleBold, Some(workspace::KEY_CONTEXT)),
        KeyBinding::new("cmd-i", ToggleItalic, Some(workspace::KEY_CONTEXT)),
        KeyBinding::new("cmd-shift-h", ToggleHighlight, Some(workspace::KEY_CONTEXT)),
        // The main window, a note's own and the capture panel: whatever takes the text.
        KeyBinding::new("cmd-alt-shift-v", PasteWithFormatting, None),
        KeyBinding::new("cmd-p", PrintNote, Some(workspace::KEY_CONTEXT)),
        KeyBinding::new("cmd-\\", ToggleSidebar, Some(workspace::KEY_CONTEXT)),
        KeyBinding::new(
            "cmd-shift-\\",
            ToggleFocusMode,
            Some(workspace::KEY_CONTEXT),
        ),
        KeyBinding::new("cmd-shift-i", ToggleNoteInfo, Some(workspace::KEY_CONTEXT)),
        KeyBinding::new("escape", CloseNoteInfo, Some(workspace::INFO_CONTEXT)),
        KeyBinding::new("left", PreviousInfoTab, Some(workspace::INFO_CONTEXT)),
        KeyBinding::new("right", NextInfoTab, Some(workspace::INFO_CONTEXT)),
        KeyBinding::new("up", PreviousSection, Some(workspace::INFO_CONTEXT)),
        KeyBinding::new("down", NextSection, Some(workspace::INFO_CONTEXT)),
        // While a version is being looked at, in the overlay or on the sheet. These come
        // after the overlay's own keys, and so before them.
        KeyBinding::new("escape", BackToVersions, Some(workspace::VERSION_CONTEXT)),
        KeyBinding::new("left", ShowThisChange, Some(workspace::VERSION_CONTEXT)),
        KeyBinding::new("right", ShowSinceThen, Some(workspace::VERSION_CONTEXT)),
        KeyBinding::new("up", NewerVersion, Some(workspace::VERSION_CONTEXT)),
        KeyBinding::new("down", OlderVersion, Some(workspace::VERSION_CONTEXT)),
        KeyBinding::new("enter", OpenComparison, Some(workspace::VERSION_CONTEXT)),
        KeyBinding::new(
            "escape",
            CloseComparison,
            Some(workspace::COMPARISON_CONTEXT),
        ),
        KeyBinding::new("left", ShowThisChange, Some(workspace::COMPARISON_CONTEXT)),
        KeyBinding::new("right", ShowSinceThen, Some(workspace::COMPARISON_CONTEXT)),
        KeyBinding::new("up", NewerVersion, Some(workspace::COMPARISON_CONTEXT)),
        KeyBinding::new("down", OlderVersion, Some(workspace::COMPARISON_CONTEXT)),
        KeyBinding::new(
            "pageup",
            ComparisonPageUp,
            Some(workspace::COMPARISON_CONTEXT),
        ),
        KeyBinding::new(
            "pagedown",
            ComparisonPageDown,
            Some(workspace::COMPARISON_CONTEXT),
        ),
        KeyBinding::new(
            "space",
            ComparisonPageDown,
            Some(workspace::COMPARISON_CONTEXT),
        ),
        KeyBinding::new(
            "shift-space",
            ComparisonPageUp,
            Some(workspace::COMPARISON_CONTEXT),
        ),
        // The Explore page (the plan, section 3.24).
        KeyBinding::new("left", ExploreLeft, Some(workspace::EXPLORE_CONTEXT)),
        KeyBinding::new("right", ExploreRight, Some(workspace::EXPLORE_CONTEXT)),
        KeyBinding::new("up", ExploreUp, Some(workspace::EXPLORE_CONTEXT)),
        KeyBinding::new("down", ExploreDown, Some(workspace::EXPLORE_CONTEXT)),
        KeyBinding::new("enter", ExploreGo, Some(workspace::EXPLORE_CONTEXT)),
        KeyBinding::new("backspace", ExploreBack, Some(workspace::EXPLORE_CONTEXT)),
        KeyBinding::new("escape", ExploreEveryNote, Some(workspace::EXPLORE_CONTEXT)),
        KeyBinding::new("=", ExploreZoomIn, Some(workspace::EXPLORE_CONTEXT)),
        KeyBinding::new("+", ExploreZoomIn, Some(workspace::EXPLORE_CONTEXT)),
        KeyBinding::new("-", ExploreZoomOut, Some(workspace::EXPLORE_CONTEXT)),
        KeyBinding::new("0", ExploreWholeMap, Some(workspace::EXPLORE_CONTEXT)),
        KeyBinding::new("cmd-=", ExploreZoomIn, Some(workspace::EXPLORE_CONTEXT)),
        KeyBinding::new("cmd-+", ExploreZoomIn, Some(workspace::EXPLORE_CONTEXT)),
        KeyBinding::new("cmd--", ExploreZoomOut, Some(workspace::EXPLORE_CONTEXT)),
        KeyBinding::new("cmd-0", ExploreWholeMap, Some(workspace::EXPLORE_CONTEXT)),
        // The Links page (the plan, section 3.31).
        KeyBinding::new("left", LinkLeft, Some(workspace::LINKS_KEYS)),
        KeyBinding::new("right", LinkRight, Some(workspace::LINKS_KEYS)),
        KeyBinding::new("up", LinkAbove, Some(workspace::LINKS_KEYS)),
        KeyBinding::new("down", LinkBelow, Some(workspace::LINKS_KEYS)),
        KeyBinding::new("enter", OpenChosenLink, Some(workspace::LINKS_KEYS)),
        KeyBinding::new("space", ToggleLinkDetails, Some(workspace::LINKS_KEYS)),
        KeyBinding::new("escape", CloseLinkDetails, Some(workspace::LINKS_CONTEXT)),
        KeyBinding::new(
            "cmd-backspace",
            TrashChosenLink,
            Some(workspace::LINKS_KEYS),
        ),
        KeyBinding::new("cmd-v", PasteLink, Some(workspace::LINKS_KEYS)),
        KeyBinding::new("cmd-f", SearchLinks, Some(workspace::LINKS_CONTEXT)),
        KeyBinding::new("/", SearchLinks, Some(workspace::LINKS_KEYS)),
        KeyBinding::new("cmd-n", AddLink, Some(workspace::LINKS_CONTEXT)),
        KeyBinding::new("cmd-e", ReadChosenLink, Some(workspace::LINKS_CONTEXT)),
        KeyBinding::new("cmd-e", ReadChosenLink, Some(workspace::PAGE_CONTEXT)),
        KeyBinding::new("escape", CloseLinkDetails, Some(workspace::PAGE_CONTEXT)),
        KeyBinding::new(
            "cmd-shift-h",
            HighlightPassage,
            Some(workspace::PAGE_CONTEXT),
        ),
        KeyBinding::new("up", ScrollPage { by: -8 }, Some(workspace::PAGE_KEYS)),
        KeyBinding::new("down", ScrollPage { by: 8 }, Some(workspace::PAGE_KEYS)),
        KeyBinding::new("pageup", ScrollPage { by: -90 }, Some(workspace::PAGE_KEYS)),
        KeyBinding::new(
            "pagedown",
            ScrollPage { by: 90 },
            Some(workspace::PAGE_KEYS),
        ),
        KeyBinding::new("space", ScrollPage { by: 90 }, Some(workspace::PAGE_KEYS)),
        KeyBinding::new(
            "shift-space",
            ScrollPage { by: -90 },
            Some(workspace::PAGE_KEYS),
        ),
        KeyBinding::new("escape", CloseAddLink, Some(workspace::ADD_LINK_CONTEXT)),
        KeyBinding::new("cmd-enter", SaveLink, Some(workspace::ADD_LINK_CONTEXT)),
        // The keyboard in the columns (the plan, section 3.8).
        KeyBinding::new("cmd-alt-1", FocusSidebar, Some(workspace::KEY_CONTEXT)),
        KeyBinding::new("cmd-alt-2", FocusNoteList, Some(workspace::KEY_CONTEXT)),
        KeyBinding::new("cmd-alt-3", FocusNote, Some(workspace::KEY_CONTEXT)),
        KeyBinding::new("tab", FocusNextColumn, Some(workspace::COLUMN_CONTEXT)),
        KeyBinding::new(
            "shift-tab",
            FocusPreviousColumn,
            Some(workspace::COLUMN_CONTEXT),
        ),
        KeyBinding::new("tab", FocusNextColumn, Some(workspace::SHEET_CONTEXT)),
        KeyBinding::new(
            "shift-tab",
            FocusPreviousColumn,
            Some(workspace::SHEET_CONTEXT),
        ),
        KeyBinding::new("down", SelectNextRow, Some(workspace::COLUMN_CONTEXT)),
        KeyBinding::new("up", SelectPreviousRow, Some(workspace::COLUMN_CONTEXT)),
        // Several notes at once, in the list.
        KeyBinding::new(
            "shift-down",
            ExtendSelectionDown,
            Some(workspace::COLUMN_CONTEXT),
        ),
        KeyBinding::new(
            "shift-up",
            ExtendSelectionUp,
            Some(workspace::COLUMN_CONTEXT),
        ),
        KeyBinding::new("cmd-a", SelectAll, Some(workspace::COLUMN_CONTEXT)),
        KeyBinding::new("escape", SelectOneNote, Some(workspace::COLUMN_CONTEXT)),
        KeyBinding::new("cmd-shift-a", DeselectNote, Some(workspace::KEY_CONTEXT)),
        // In a text field or the editor these are its own, and about its text.
        KeyBinding::new("cmd-z", Undo, Some(workspace::KEY_CONTEXT)),
        KeyBinding::new("cmd-shift-z", Redo, Some(workspace::KEY_CONTEXT)),
        KeyBinding::new("home", SelectFirstRow, Some(workspace::COLUMN_CONTEXT)),
        KeyBinding::new("end", SelectLastRow, Some(workspace::COLUMN_CONTEXT)),
        KeyBinding::new("alt-up", SelectFirstRow, Some(workspace::COLUMN_CONTEXT)),
        KeyBinding::new("alt-down", SelectLastRow, Some(workspace::COLUMN_CONTEXT)),
        KeyBinding::new("left", CloseRow, Some(workspace::COLUMN_CONTEXT)),
        KeyBinding::new(
            "right",
            OpenRow { unfold: true },
            Some(workspace::COLUMN_CONTEXT),
        ),
        KeyBinding::new(
            "enter",
            OpenRow { unfold: false },
            Some(workspace::COLUMN_CONTEXT),
        ),
        KeyBinding::new("cmd-?", OpenGuide, None),
        KeyBinding::new("cmd-shift-f", SearchNotes, Some(workspace::KEY_CONTEXT)),
        KeyBinding::new("cmd-alt-[", FoldHeading, Some(workspace::KEY_CONTEXT)),
        KeyBinding::new("cmd-alt-]", UnfoldHeading, Some(workspace::KEY_CONTEXT)),
        KeyBinding::new("cmd-f", FindInNote, Some(workspace::KEY_CONTEXT)),
        KeyBinding::new("cmd-alt-f", ReplaceInNote, Some(workspace::KEY_CONTEXT)),
        KeyBinding::new("cmd-g", FindNext, Some(workspace::KEY_CONTEXT)),
        KeyBinding::new("cmd-shift-g", FindPrevious, Some(workspace::KEY_CONTEXT)),
        KeyBinding::new("alt-enter", FollowLink, Some(workspace::KEY_CONTEXT)),
        // Milestone 8: the size of a note's text. `⌘+` is `⌘=` with or without `⇧`. The
        // menu shows the first of an action's keys, which is the one macOS writes.
        KeyBinding::new("cmd-+", IncreaseTextSize, Some(workspace::KEY_CONTEXT)),
        KeyBinding::new("cmd-=", IncreaseTextSize, Some(workspace::KEY_CONTEXT)),
        KeyBinding::new("cmd--", DecreaseTextSize, Some(workspace::KEY_CONTEXT)),
        KeyBinding::new("cmd-0", ResetTextSize, Some(workspace::KEY_CONTEXT)),
        // In the search field, the arrows move through the results. These come after
        // the field's own keys for the arrows, so these are the ones taken.
        KeyBinding::new("down", NextSearchResult, Some(workspace::SEARCH_FIELD_KEYS)),
        KeyBinding::new(
            "up",
            PreviousSearchResult,
            Some(workspace::SEARCH_FIELD_KEYS),
        ),
        KeyBinding::new(
            "shift-enter",
            FindPrevious,
            Some(workspace::FIND_FIELD_KEYS),
        ),
    ]);
}

/// Opens a page of the website in the browser.
fn open_page(page: &str, cx: &mut App) {
    cx.open_url(&format!("{}{page}", about_window::WEBSITE));
}

fn insert_diagram(family: Family) -> Box<dyn Action> {
    Box::new(InsertDiagram { family })
}

fn toggle_block(block: Block) -> Box<dyn Action> {
    Box::new(ToggleBlock { block })
}

fn pen(highlight: Highlight) -> Box<dyn Action> {
    Box::new(SetHighlight { highlight })
}

fn insert_callout(callout: Callout) -> Box<dyn Action> {
    Box::new(InsertCallout { callout })
}

/// The commands the palette lists, in the order it shows them when nothing is typed.
/// Each is the same action a menu item or a key sends.
pub fn palette_commands() -> Vec<(&'static str, Box<dyn Action>)> {
    vec![
        (lang::common::new_note(), Box::new(NewNote)),
        (lang::common::new_folder(), Box::new(NewFolder)),
        (
            lang::commands::open_markdown_file(),
            Box::new(OpenMarkdownFile),
        ),
        (
            lang::common::new_note_from_template(),
            Box::new(ChooseTemplate::default()),
        ),
        (lang::common::new_template(), Box::new(NewTemplate)),
        (
            lang::common::save_note_as_template(),
            Box::new(SaveOpenNoteAsTemplate),
        ),
        (
            lang::commands::new_template_for_daily_notes(),
            Box::new(MakeDailyTemplate),
        ),
        (lang::common::manage_templates(), Box::new(ManageTemplates)),
        (
            lang::common::customise_folder(),
            Box::new(CustomiseShownFolder),
        ),
        (lang::board::show_notes_as_a_board(), Box::new(ToggleBoard)),
        (lang::board::show_notes_as_a_list(), Box::new(ToggleBoard)),
        (lang::board::new_column(), Box::new(NewColumn)),
        (lang::common::rename_tag(), Box::new(RenameShownTag)),
        (lang::common::remove_tag(), Box::new(RemoveShownTag)),
        (lang::commands::go_to_today(), Box::new(ShowToday)),
        (
            lang::commands::show_daily_notes_as_a_calendar(),
            Box::new(ShowDays),
        ),
        (
            lang::commands::show_daily_notes_by_week(),
            Box::new(SetDaysByWeek { on: true }),
        ),
        (
            lang::commands::show_daily_notes_by_month(),
            Box::new(SetDaysByWeek { on: false }),
        ),
        (
            lang::commands::show_daily_notes_in_all_notes(),
            Box::new(SetDaysInAllNotes { on: true }),
        ),
        (
            lang::commands::leave_daily_notes_out_of_all(),
            Box::new(SetDaysInAllNotes { on: false }),
        ),
        (
            lang::commands::show_empty_daily_notes(),
            Box::new(SetShowEmptyDays { on: true }),
        ),
        (
            lang::commands::hide_empty_daily_notes(),
            Box::new(SetShowEmptyDays { on: false }),
        ),
        (lang::common::previous_day(), Box::new(PreviousDay)),
        (lang::common::next_day(), Box::new(NextDay)),
        (
            lang::commands::show_or_hide_sidebar(),
            Box::new(ToggleSidebar),
        ),
        (
            lang::commands::show_or_hide_note_list(),
            Box::new(ToggleNoteList),
        ),
        (
            lang::commands::enter_or_exit_focus_mode(),
            Box::new(ToggleFocusMode),
        ),
        (
            lang::commands::show_or_hide_note_info(),
            Box::new(ToggleNoteInfo),
        ),
        (lang::common::show_earlier_versions(), Box::new(ShowHistory)),
        (
            lang::commands::open_comparison_with_version(),
            Box::new(OpenComparison),
        ),
        (
            lang::commands::close_comparison(),
            Box::new(CloseComparison),
        ),
        (lang::commands::show_newer_version(), Box::new(NewerVersion)),
        (lang::commands::show_older_version(), Box::new(OlderVersion)),
        (
            lang::commands::compare_this_change(),
            Box::new(ShowThisChange),
        ),
        (
            lang::commands::compare_since_then(),
            Box::new(ShowSinceThen),
        ),
        (lang::commands::restore_version(), Box::new(RestoreVersion)),
        (lang::commands::copy_version(), Box::new(CopyVersion)),
        (
            lang::commands::compare_conflict_copy(),
            Box::new(CompareConflict),
        ),
        (lang::common::keep_this_note(), Box::new(KeepThisNote)),
        (lang::common::use_my_version(), Box::new(UseMyVersion)),
        (
            lang::common::clear_this_notes_history(),
            Box::new(ClearNoteHistory),
        ),
        (
            lang::commands::clear_the_history_of_every_note(),
            Box::new(ClearHistory),
        ),
        (lang::common::deselect_note(), Box::new(DeselectNote)),
        (lang::commands::go_to_sidebar(), Box::new(FocusSidebar)),
        (lang::commands::go_to_note_list(), Box::new(FocusNoteList)),
        (lang::commands::go_to_note(), Box::new(FocusNote)),
        (lang::commands::show_all_notes(), Box::new(ShowAllNotes)),
        (lang::commands::show_inbox(), Box::new(ShowInbox)),
        (lang::common::search_all_notes(), Box::new(SearchNotes)),
        (lang::common::find_in_note(), Box::new(FindInNote)),
        (
            lang::commands::find_and_replace_in_note(),
            Box::new(ReplaceInNote),
        ),
        (
            lang::common::switch_between_edit_and_read(),
            Box::new(ToggleEditRead),
        ),
        (
            lang::common::edit_as_source(),
            Box::new(SetNoteMode {
                editor: Some(EditorStyle::Source),
            }),
        ),
        (
            lang::common::edit_inline(),
            Box::new(SetNoteMode {
                editor: Some(EditorStyle::Inline),
            }),
        ),
        (
            lang::common::read_note(),
            Box::new(SetNoteMode { editor: None }),
        ),
        (
            lang::commands::show_or_hide_folders(),
            Box::new(ToggleFoldersSection),
        ),
        (
            lang::commands::show_or_hide_searches(),
            Box::new(ToggleSearchesSection),
        ),
        (
            lang::commands::show_or_hide_tags(),
            Box::new(ToggleTagsSection),
        ),
        (lang::commands::keep_this_search(), Box::new(KeepSearch)),
        (lang::common::make_text_bigger(), Box::new(IncreaseTextSize)),
        (
            lang::common::make_text_smaller(),
            Box::new(DecreaseTextSize),
        ),
        (lang::common::actual_size(), Box::new(ResetTextSize)),
        (
            lang::commands::toggle_full_width(),
            Box::new(ToggleFullWidth),
        ),
        (
            lang::commands::toggle_typewriter_scrolling(),
            Box::new(ToggleTypewriter),
        ),
        (
            lang::commands::toggle_dimming_of_other_paragraphs(),
            Box::new(ToggleDimming),
        ),
        (lang::common::fold_heading(), Box::new(FoldHeading)),
        (lang::common::unfold_heading(), Box::new(UnfoldHeading)),
        (
            lang::commands::fold_all_headings(),
            Box::new(FoldAllHeadings),
        ),
        (
            lang::commands::unfold_all_headings(),
            Box::new(UnfoldAllHeadings),
        ),
        (lang::common::bold(), Box::new(ToggleBold)),
        (lang::common::italic(), Box::new(ToggleItalic)),
        (lang::common::highlight(), Box::new(ToggleHighlight)),
        (
            lang::commands::highlight_colour_yellow(),
            pen(Highlight::Yellow),
        ),
        (
            lang::commands::highlight_colour_orange(),
            pen(Highlight::Orange),
        ),
        (
            lang::commands::highlight_colour_pink(),
            pen(Highlight::Pink),
        ),
        (
            lang::commands::highlight_colour_purple(),
            pen(Highlight::Purple),
        ),
        (
            lang::commands::highlight_colour_blue(),
            pen(Highlight::Blue),
        ),
        (
            lang::commands::highlight_colour_green(),
            pen(Highlight::Green),
        ),
        (lang::common::strikethrough(), Box::new(ToggleStrikethrough)),
        (lang::common::code(), Box::new(ToggleCode)),
        (lang::common::link(), Box::new(MakeLink)),
        (lang::common::remove_link(), Box::new(RemoveLink)),
        (lang::common::heading_1(), toggle_block(Block::Heading(1))),
        (lang::common::heading_2(), toggle_block(Block::Heading(2))),
        (lang::common::heading_3(), toggle_block(Block::Heading(3))),
        (lang::common::bulleted_list(), toggle_block(Block::Bulleted)),
        (lang::common::numbered_list(), toggle_block(Block::Numbered)),
        (lang::common::toggle_todo(), Box::new(ToggleTaskAtCaret)),
        (lang::common::quotation(), toggle_block(Block::Quotation)),
        (lang::common::insert_table(), Box::new(InsertTable)),
        (lang::common::convert_to_table(), Box::new(ConvertToTable)),
        (
            lang::commands::insert_flowchart(),
            insert_diagram(Family::Flowchart),
        ),
        (
            lang::commands::insert_sequence_diagram(),
            insert_diagram(Family::Sequence),
        ),
        (
            lang::commands::insert_state_diagram(),
            insert_diagram(Family::State),
        ),
        (
            lang::commands::insert_class_diagram(),
            insert_diagram(Family::Class),
        ),
        (
            lang::commands::insert_entity_relationship_diagram(),
            insert_diagram(Family::Entity),
        ),
        (
            lang::commands::insert_mind_map(),
            insert_diagram(Family::MindMap),
        ),
        (
            lang::commands::insert_note_callout(),
            insert_callout(Callout::Note),
        ),
        (
            lang::commands::insert_tip_callout(),
            insert_callout(Callout::Tip),
        ),
        (
            lang::commands::insert_important_callout(),
            insert_callout(Callout::Important),
        ),
        (
            lang::commands::insert_warning_callout(),
            insert_callout(Callout::Warning),
        ),
        (
            lang::commands::insert_caution_callout(),
            insert_callout(Callout::Caution),
        ),
        (
            lang::commands::insert_table_row_above(),
            Box::new(InsertTableRowAbove),
        ),
        (
            lang::commands::insert_table_row_below(),
            Box::new(InsertTableRowBelow),
        ),
        (
            lang::commands::insert_table_column_left(),
            Box::new(InsertTableColumnLeft),
        ),
        (
            lang::commands::insert_table_column_right(),
            Box::new(InsertTableColumnRight),
        ),
        (lang::commands::delete_table_row(), Box::new(DeleteTableRow)),
        (
            lang::commands::delete_table_column(),
            Box::new(DeleteTableColumn),
        ),
        (
            lang::commands::move_table_row_up(),
            Box::new(MoveTableRowUp),
        ),
        (
            lang::commands::move_table_row_down(),
            Box::new(MoveTableRowDown),
        ),
        (
            lang::commands::move_table_column_left(),
            Box::new(MoveTableColumnLeft),
        ),
        (
            lang::commands::move_table_column_right(),
            Box::new(MoveTableColumnRight),
        ),
        (
            lang::commands::align_table_column_left(),
            Box::new(AlignTableColumnLeft),
        ),
        (
            lang::commands::centre_table_column(),
            Box::new(AlignTableColumnCentre),
        ),
        (
            lang::commands::align_table_column_right(),
            Box::new(AlignTableColumnRight),
        ),
        (lang::common::tidy_table(), Box::new(TidyTable)),
        (
            lang::common::paste_with_formatting(),
            Box::new(PasteWithFormatting),
        ),
        (lang::common::add_image_or_file(), Box::new(AddImageOrFile)),
        (
            lang::common::add_image_from_address(),
            Box::new(AddImageFromUrl),
        ),
        (
            lang::common::open_note_in_new_window(),
            Box::new(OpenNoteWindow),
        ),
        (lang::commands::share_note(), Box::new(ShareOpenNote)),
        (lang::commands::print_note(), Box::new(PrintNote)),
        (lang::common::export_as_web_page(), Box::new(ExportHtml)),
        (lang::common::export_as_pdf(), Box::new(ExportPdf)),
        (
            lang::common::export_as_word_document(),
            Box::new(ExportWord),
        ),
        (lang::common::quick_capture(), Box::new(ToggleCapture)),
        (lang::commands::show_todo(), Box::new(ShowTodo)),
        (
            lang::commands::show_todos_as_a_calendar(),
            Box::new(SetTodoView {
                view: TodoView::Calendar,
            }),
        ),
        (
            lang::commands::show_todos_by_week(),
            Box::new(SetTodosByWeek { on: true }),
        ),
        (
            lang::commands::show_todos_by_month(),
            Box::new(SetTodosByWeek { on: false }),
        ),
        (
            lang::commands::show_todos_as_a_board(),
            Box::new(SetTodoView {
                view: TodoView::Board,
            }),
        ),
        (
            lang::commands::show_todos_as_a_list(),
            Box::new(SetTodoView {
                view: TodoView::List,
            }),
        ),
        (lang::commands::filter_todos(), Box::new(ShowTodoScopeMenu)),
        (
            lang::commands::show_all_todos(),
            Box::new(SetTodoScope {
                scope: TodoScope::All,
            }),
        ),
        (lang::common::show_links(), Box::new(ShowLinks)),
        (lang::common::add_a_link(), Box::new(AddLink)),
        (
            lang::common::save_from_your_browser(),
            Box::new(ShowBookmark),
        ),
        (lang::common::check_for_dead_links(), Box::new(CheckLinks)),
        (lang::commands::explore_notes(), Box::new(ShowExplore)),
        (
            lang::commands::explore_links_of_note(),
            Box::new(ExploreOpenNote),
        ),
        (lang::common::add_a_todo(), Box::new(ToggleTodoCapture)),
        (
            lang::commands::pin_or_unpin_note(),
            Box::new(TogglePinOpenNote),
        ),
        (lang::common::rename_note(), Box::new(RenameOpenNote)),
        (lang::common::duplicate_note(), Box::new(DuplicateOpenNote)),
        (lang::common::add_tag(), Box::new(AddTagToOpenNote)),
        (lang::mentions::link_mentions(), Box::new(LinkMentions)),
        (lang::moving_text::merge_into(), Box::new(MergeInto)),
        (
            lang::moving_text::move_to_new_note(),
            Box::new(MoveToNewNote),
        ),
        (
            lang::commands::sort_notes_by_date_edited(),
            Box::new(SetNoteSort { by: SortBy::Edited }),
        ),
        (
            lang::commands::sort_notes_by_date_created(),
            Box::new(SetNoteSort {
                by: SortBy::Created,
            }),
        ),
        (
            lang::commands::sort_notes_by_name(),
            Box::new(SetNoteSort { by: SortBy::Title }),
        ),
        (
            lang::commands::move_note_to_trash(),
            Box::new(TrashOpenNote),
        ),
        (lang::commands::show_trash(), Box::new(ShowTrash)),
        (lang::common::empty_trash(), Box::new(EmptyTrash)),
        (lang::common::import_from_bear(), Box::new(ImportFromBear)),
        (lang::common::import_links(), Box::new(ImportLinks)),
        (lang::common::settings(), Box::new(OpenSettings)),
        (lang::common::close_window(), Box::new(CloseWindow)),
        (
            lang::commands::enter_or_exit_full_screen(),
            Box::new(ToggleFullScreen),
        ),
        (lang::commands::minimise_window(), Box::new(MinimiseWindow)),
        (lang::commands::zoom_window(), Box::new(ZoomWindow)),
        (lang::common::about_russ_md(), Box::new(ShowAbout)),
        (lang::common::check_for_updates(), Box::new(CheckForUpdates)),
        (lang::commands::russ_md_guide(), Box::new(OpenGuide)),
        (
            lang::common::keyboard_shortcuts(),
            Box::new(OpenShortcutsGuide),
        ),
        (
            lang::common::troubleshooting(),
            Box::new(OpenTroubleshooting),
        ),
        (lang::common::release_notes(), Box::new(OpenReleaseNotes)),
        (lang::commands::hide_russ_md(), Box::new(HideApp)),
        (lang::commands::hide_other_apps(), Box::new(HideOtherApps)),
        (lang::commands::show_all_apps(), Box::new(ShowAllApps)),
        (lang::common::quit_russ_md(), Box::new(Quit)),
    ]
}

/// Does something to the window in front, if it is the main window or Settings. The
/// capture panel and the quick entry box are not windows to minimise or zoom.
fn with_window_in_front(cx: &mut App, then: impl FnOnce(&mut Window) + 'static) {
    if !(main_window::is_in_front(cx) || settings_window::is_in_front(cx)) {
        return;
    }
    let Some(window) = cx.active_window() else {
        return;
    };
    // The window may be the one this action came through, which cannot be reached
    // until it has finished with it.
    cx.defer(move |cx| {
        let _ = window.update(cx, |_, window, _| then(window));
    });
}

/// Gives a system-wide shortcut new keys and takes them from the system at once. Keys
/// the other shortcut has are refused; Settings says so before it asks.
fn set_hotkey(hotkey: Hotkey, shortcut: Option<Shortcut>, cx: &mut App) {
    let taken = shortcut.as_ref().is_some_and(|shortcut| {
        Session::global(cx)
            .settings
            .hotkey_taken_by(hotkey, shortcut)
            .is_some()
    });
    if !taken {
        Session::change(cx, |session| {
            session.settings.set_hotkey(hotkey, shortcut.as_ref());
        });
    }
    // The shortcuts were let go while the new one was pressed.
    settings_window::record_hotkey(None, cx);
    hotkeys::apply(cx);
}

/// What stands in for the system-wide shortcuts in a driver build, which cannot press a
/// key that the system holds: the same keys, sent to one of the app's windows, and one
/// that closes the main window and then acts as the capture shortcut would with no
/// window open.
/// Sends the view with the keyboard in the window called `title` what macOS sends while
/// an input method composes, a step at a time. AppKit calls back into GPUI, which must
/// be free to answer, and a frame is drawn between one step and the next, as between one
/// key press and the next.
#[cfg(feature = "driver")]
fn compose_in(title: &'static str, cx: &mut App) {
    let pause = std::env::var("RUSSMD_DRIVER_COMPOSE_MS")
        .ok()
        .and_then(|pause| pause.parse().ok())
        .unwrap_or(150);
    cx.spawn(async move |cx| {
        for step in crate::system::COMPOSING {
            crate::system::compose_step(title, step);
            cx.background_executor()
                .timer(std::time::Duration::from_millis(pause))
                .await;
        }
        eprintln!("russmd: compose: end");
    })
    .detach();
}

#[cfg(feature = "driver")]
pub fn register_for_driver(cx: &mut App) {
    crate::inline_proof::bind(cx);
    // The native menu bar cannot be reached by the driver: this prints Open Recent, and
    // the menu keys pick from it.
    cx.on_action(|_: &PrintRecentFiles, cx| {
        let files = crate::recent::files(cx);
        let home = crate::session::Session::global(cx).home.clone();
        let mut entries: Vec<crate::menus::Entry> = russmd_core::recent::labelled(&files, &home)
            .into_iter()
            .map(|(label, path)| crate::menus::Entry::item(label, OpenRecentFile { path }))
            .collect();
        entries.push(crate::menus::Entry::item(
            lang::common::clear_menu(),
            ClearRecentFiles,
        ));
        crate::menus::print(entries, cx);
    });
    cx.bind_keys([KeyBinding::new("ctrl-alt-shift-r", PrintRecentFiles, None)]);
    cx.on_action(|_: &CloseWindowThenCapture, cx| {
        main_window::close(cx);
        cx.spawn(async move |cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(2))
                .await;
            cx.update(|cx| cx.dispatch_action(&ToggleCapture));
        })
        .detach();
    });
    // The menu bar icon, which the driver cannot click. The first presses the real icon
    // through the object that hears its clicks; the second prints the icon's menu, whose
    // entries are then picked like any other printed menu's.
    cx.on_action(|_: &PressMenuBarIcon, _| {
        if !crate::status_item::press() {
            eprintln!("russmd: menu bar icon: not shown");
        }
    });
    cx.on_action(|_: &PrintMenuBarMenu, cx| {
        let entries = crate::status_item::menu()
            .into_iter()
            .map(|line| match line {
                Some((label, action)) => crate::menus::Entry::Item {
                    label: label.into(),
                    action,
                    disabled: false,
                    ticked: false,
                },
                None => crate::menus::Entry::Separator,
            })
            .collect();
        crate::menus::print(entries, cx);
    });
    cx.on_action(|_: &PrintMenuBar, cx| crate::menu_bar::print(cx));
    let pressed = std::cell::Cell::new(0);
    cx.on_action(move |_: &OpenDriverAddress, cx| {
        let named = std::env::var("RUSSMD_DRIVER_OPEN").unwrap_or_default();
        match named
            .split_whitespace()
            .nth(pressed.replace(pressed.get() + 1))
        {
            Some(address) => crate::opening::answer(vec![address.to_owned()], cx),
            None => eprintln!("russmd: open: RUSSMD_DRIVER_OPEN names no more addresses"),
        }
    });
    cx.on_action(|_: &AskDriverService, _| {
        let words = std::env::var("RUSSMD_DRIVER_SERVICE").unwrap_or_default();
        crate::services::ask(&words);
    });
    cx.on_action(|_: &OpenInlineProof, cx| crate::inline_proof::open(cx));
    cx.on_action(|_: &ComposeInInlineProof, cx| compose_in("Inline proof", cx));
    cx.on_action(|_: &ComposeInNote, cx| compose_in(russmd_core::APP_NAME, cx));
    cx.on_action(|_: &PrintWindowButtons, cx| {
        cx.spawn(async move |_| crate::system::print_window_buttons())
            .detach();
    });
    cx.on_action(|_: &WakeAccessibility, cx| {
        // AppKit asks GPUI for the tree, and GPUI must be free to answer.
        cx.spawn(async move |cx| {
            crate::system::wake_accessibility();
            cx.update(|cx| cx.refresh_windows());
        })
        .detach();
    });
    cx.on_action(|_: &PrintAccessibilityTree, cx| {
        // The window the key came through cannot be read until it has finished with it.
        cx.defer(|cx| {
            let Some(dir) = std::env::var_os("RUSSMD_DRIVER_A11Y_OUT").map(PathBuf::from) else {
                eprintln!("russmd: accessibility tree: RUSSMD_DRIVER_A11Y_OUT is not set");
                return;
            };
            for window in cx.windows() {
                let Ok((title, tree)) = window.update(cx, |_, window, _| {
                    (window.window_title(), window.debug_a11y_tree_json())
                }) else {
                    continue;
                };
                let file = dir.join(format!("a11y-{}.json", title.replace(['/', ' '], "-")));
                match tree {
                    Some(tree) => match std::fs::write(&file, tree) {
                        Ok(()) => eprintln!("russmd: accessibility tree: {}", file.display()),
                        Err(error) => eprintln!("russmd: accessibility tree: {error}"),
                    },
                    None => eprintln!("russmd: accessibility tree: {title}: none built yet"),
                }
            }
        });
    });
    cx.bind_keys([
        KeyBinding::new("ctrl-alt-shift-p", PrintMenuBar, None),
        KeyBinding::new("ctrl-alt-shift-y", WakeAccessibility, None),
        KeyBinding::new("ctrl-alt-shift-l", PrintWindowButtons, None),
        KeyBinding::new("ctrl-alt-shift-i", OpenInlineProof, None),
        KeyBinding::new("ctrl-alt-shift-j", ComposeInInlineProof, None),
        KeyBinding::new("ctrl-alt-shift-k", ComposeInNote, None),
        KeyBinding::new("ctrl-alt-shift-t", PrintAccessibilityTree, None),
        KeyBinding::new("ctrl-alt-space", ToggleCapture, None),
        KeyBinding::new("ctrl-alt-t", BringUpToday, None),
        KeyBinding::new("ctrl-alt-a", ToggleTodoCapture, None),
        KeyBinding::new("ctrl-alt-l", ToggleLinkCapture, None),
        KeyBinding::new("ctrl-alt-shift-w", CloseWindowThenCapture, None),
        KeyBinding::new("ctrl-alt-shift-q", ToggleQuickEntry, None),
        KeyBinding::new("ctrl-alt-shift-m", PressMenuBarIcon, None),
        KeyBinding::new("ctrl-alt-shift-n", PrintMenuBarMenu, None),
        KeyBinding::new("ctrl-alt-shift-v", PasteDriverImage, None),
        KeyBinding::new("ctrl-alt-shift-d", DropDriverFiles, None),
        KeyBinding::new("ctrl-alt-shift-o", OpenDriverAddress, None),
        KeyBinding::new("ctrl-alt-shift-s", AskDriverService, None),
        // The driver cannot hold ⌘ while it moves the pointer, which is how the editor
        // learns where a ⌘-click would lead. This asks the editor the same question for
        // the place the caret is at, and follows the answer the same way.
        KeyBinding::new(
            "ctrl-alt-shift-j",
            gpui_kit::component::input::GoToDefinition,
            Some("Input"),
        ),
    ]);
}

/// Opens the themes folder in the Finder. It is made first if it is not there, with a
/// note in it that sets out what a theme file holds; both are in the app's own folder,
/// never the notes folder, and are made off the main thread.
///
/// A `driver` build with `RUSSMD_DRIVER_NO_FINDER` set says on standard error which
/// folder it would open and leaves the Finder alone, so that a test run puts no window
/// on the desktop.
fn open_themes_folder(cx: &mut App) {
    let data_dir = Session::global(cx).data_dir.clone();
    let made =
        cx.background_spawn(async move { russmd_core::theme::ensure_themes_folder(&data_dir) });
    cx.spawn(async move |cx| match made.await {
        Ok(folder) => {
            if cfg!(feature = "driver") && std::env::var_os("RUSSMD_DRIVER_NO_FINDER").is_some() {
                eprintln!("russmd: would open {}", folder.display());
            } else {
                cx.update(|cx| cx.open_with_system(folder.as_path()));
            }
        }
        Err(error) => {
            let problem = crate::document::sentence(&error);
            cx.update(|cx| {
                cx.global_mut::<Session>().problem = Some(problem);
                cx.refresh_windows();
            });
        }
    })
    .detach();
}

/// Sets the size of a note's text from the size it is now.
fn set_text_size(to: impl FnOnce(u8) -> u8, cx: &mut App) {
    let points = to(Session::global(cx).settings.text_size());
    Session::change(cx, |session| session.settings.set_text_size(points));
}

fn set_glass(percent: u8, cx: &mut App) {
    Session::change(cx, |session| {
        session.settings.set_glass(percent);
        // As with the theme: a choice made in Settings replaces the option for this run.
        session.glass_override = None;
    });
}

/// Asks which markdown files to open, with the system's panel.
fn choose_markdown_file(cx: &mut App) {
    // A driver run cannot answer the system's panel, and names the file instead.
    #[cfg(feature = "driver")]
    if let Some(path) = std::env::var_os("RUSSMD_DRIVER_OPEN") {
        crate::opening::files(vec![path.into()], cx);
        return;
    }
    let chosen = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: true,
        prompt: Some(lang::common::open().into()),
    });
    cx.spawn(async move |cx| {
        // Cancelled, or the panel could not be shown.
        if let Ok(Ok(Some(paths))) = chosen.await {
            cx.update(|cx| crate::opening::files(paths, cx));
        }
    })
    .detach();
}

/// Asks for a notes folder with the system's folder panel.
fn choose_notes_folder(cx: &mut App) {
    let chosen = cx.prompt_for_paths(PathPromptOptions {
        files: false,
        directories: true,
        multiple: false,
        prompt: Some(lang::commands::use_this_folder().into()),
    });
    cx.spawn(async move |cx| {
        let folder = match chosen.await {
            Ok(Ok(Some(mut paths))) => paths.pop(),
            // Cancelled, or the panel could not be shown.
            _ => None,
        };
        if let Some(folder) = folder {
            cx.update(|cx| {
                settings_window::end_folder_choice(cx);
                Session::use_folder(folder, cx);
            });
        }
    })
    .detach();
}
