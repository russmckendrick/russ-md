# Saving links

**Links** is a place for web pages you want to keep, apart from your notes. Click **Links** in the sidebar, under Todo. Each page you save is a card with its title, picture and description. Click a card to open the page in your browser.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../images/saved-dark.png">
    <img src="../images/saved-light.png" alt="The Links page, with a row of collections along the top and a card for each saved page">
  </picture>
</p>

This page is about web pages. For links between your notes, see [Wiki links](finding-and-linking.md#wiki-links).

## Saving a page

There are several ways, and all but the last open the same box, with the address, a collection, tags and a note of your own. Press `↩` to save.

| From | How |
|------|-----|
| The Links page | Copy an address and press `⌘V`, or click `+` |
| Any app | Copy an address and press `⌃⌥L` |
| Your browser | Use the bookmark described below, or its [Share menu](links-and-other-apps.md#the-share-menu) |
| The menu bar icon | Choose **Link** in the quick entry box, and type or paste the address with any words you want as its note |
| A terminal | Type `russmd save` and the address, or press `u` in [the terminal version](from-a-terminal.md#the-terminal-version) |
| A card in a note | Click **Save to Links** on the card. It then says **In Links**, and a click shows the link there |

If you have saved the page before, the box says where it is and offers to show it.

### From your browser

A bookmark can send the page you are looking at.

1. Click **Save from Your Browser…** at the foot of the box, or in **Settings → Links**, and then **Copy the Bookmark**.
2. Make a new bookmark in your browser and paste what you copied as its address.
3. Click the bookmark on any page.

The box opens with the page's address and title. If you had selected some words, they are put in the note. Nothing is saved until you press Save. The browser may ask whether it can open Russ.MD.

Safari shows a globe for the bookmark and not the Russ.MD icon. A bookmark like this belongs to no website, so Safari has no icon to give it.

The bookmark works in Safari and has not yet been tried in Chrome. Some sites may not let a bookmark like this run. Copy the address and press `⌃⌥L` on those.

### From a browser or Raindrop

**File → Import Links…** brings in what you have saved elsewhere. Export your bookmarks as HTML from Safari, Chrome, Firefox or Raindrop, then choose the file. A CSV file works too, if it has a column called `url`.

Russ.MD says what is in the file before it writes anything. Folders become collections, unless you turn that off, and titles, tags, notes and dates come with the links. A link you have already is not brought twice.

The links have no pictures at first, because no site is asked for anything. To get one, open a link's details and click **Fetch Again**.

## What a site is asked

A page is asked once for its title, description and picture. That happens when you paste an address into the box, and otherwise when you save. No cookies are sent. An address on your own network, or one that seems to hold a key or a password, is saved without asking.

If the site does not answer, the card has the name of the site and no picture. **Fetch Again** in its details asks once more.

## Details

Select a card with the arrow keys and press `space`, or right-click it, to see its details. You can change the title, description, tags and collection there, and write a note about the page. Changes are saved as you make them.

`⌘⌫` moves a link to the Trash, and `⌘Z` brings it back.

## Reading a page in the app

Russ.MD saves the words of a page with its link, so you can read it without the menus and adverts round it, and without a connection. Point at a card and click the open book, or select the card and press `⌘E`. `⌘E`, `esc` or the arrow at the top left takes you back. **Open in Browser** and the button for the link's details are at the top right.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../images/reading-dark.png">
    <img src="../images/reading-light.png" alt="A saved page open in the reader, with a highlighted passage and the link's details beside it">
  </picture>
</p>

Saved articles use the same reading column as notes. The scrollbar stays at the edge of the reading pane, including when you open Details.

Pictures are left out. Some pages have no text to save, such as those that need a sign-in or that only work in a browser. The reader says so and offers to open the page instead.

For a page you saved before, or one that did not answer, the text is fetched the first time you read it. To fetch it again, right-click the text and choose **Fetch Text Again**. That replaces the text you had.

To save links without their text, turn off **Save the page's text** in **Settings → Links**.

### Finding words in a page

Press `⌘F` while you are reading. `↩` goes to the next match, `⇧↩` to the one before, and `esc` closes the bar.

### Highlights

Select some words in the reader and press `⇧⌘H`, or click **Highlight**. Do the same inside a highlight to remove it. A link's highlights are listed in its details, and a click on one goes to it in the page.

You can highlight in [the terminal version](from-a-terminal.md#saved-links) too, and what you mark in one shows in the other.

Highlights are kept as words. If you fetch the text again and the page has changed, a passage that is no longer there stays in the details but is not marked in the page.

## Collections

A collection is a group of links. Click `+` beside the collections to make one, and drag cards on to it. You can also drag one collection on to another to put it inside. Links in no collection are under **Unsorted**.

Right-click a collection to rename it or to give it an icon, a colour and a description. **Move to Trash** takes its links with it, and `⌘Z` brings it all back.

Collections are along the top of the page. To have them in the sidebar, where Folders is, go to **Settings → Links**.

## Finding a link

- `⌘F` on the Links page searches titles, descriptions, addresses, tags, your own notes and the text of the pages you have saved. When the words are only in the page's text, the card shows the line they are in.
- `⌘K` offers links as well as notes. Choosing one opens the page.
- Links and notes share [tags](finding-and-linking.md#tags). A tag in the sidebar lists both, and so does a search for `#tag` with `⇧⌘F`. Any other search with `⇧⌘F` is of your notes only.

Click the name at the top of the page to choose the order of the links. The buttons at the top right switch between cards and a list, and the slider beside them makes the cards larger or smaller. The magnifier opens the search, and `+` saves a link.

## Finding dead links

Click the name at the top of the page and choose **Check for Dead Links**, or find it with `⌘K`. Russ.MD asks each site whether your page is still there. It only does this when you ask. To check one link, right-click it and choose **Check Whether It Is Dead**.

A link is dead when:

- the site says there is no such page
- the site no longer exists
- the address now leads to the site's front page.

Dead links are marked and listed under **Dead links**, beside your collections. Nothing is removed. If the text of the page was saved, you can still read it. The details of a dead link say what was found, and **Check Again** asks once more.

Some sites do not say, because they are down, need a sign-in or turn the app away. Those links are counted but not marked. Addresses on your own network, and ones that seem to hold a key or a password, are not checked.

## How links are kept

Each link is a small markdown file in the `Links` folder of your notes folder, and a collection is a folder inside it. Pictures are in `assets/`, as they are for notes. This is a whole link:

```markdown
---
saved: 2026-12-25T14:32:00
---
# Practical Typography

[![Practical Typography](../assets/2026/12/Practical%20Typography.jpg)](https://practicaltypography.com "practicaltypography.com · A book on setting text well")

#type #reference

Read the chapter on line length again.

## Highlights

> A line should be between 45 and 90 characters long.

## Page text

The words of the page, as markdown.
```

The last two parts are there only if there is something to put in them. Write your own note above them.

An ordinary note in that folder is still a note, and is listed with the others. **Settings → Links** can change the folder's name. That moves nothing: links in the old folder become ordinary notes.

Links are left out of All notes, Todo and Explore, and cannot be reached with a wiki link. [In a terminal](from-a-terminal.md), the terminal version lists them and `russmd save` adds one, but `russmd search` does not look in them. An [AI assistant](ai-assistants.md) you have given access can find and read them, and a collection can be made private as any folder can.
