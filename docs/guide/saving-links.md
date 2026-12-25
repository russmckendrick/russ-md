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
| Your browser | Use the bookmark described below |
| The menu bar icon | Choose **Link** in the quick entry box, and type or paste the address with any words you want as its note |
| A card in a note | Click **Save to Links** on the card. It then says **In Links**, and a click shows the link there |

If you have saved the page before, the box says where it is and offers to show it.

### From your browser

A bookmark can send the page you are looking at.

1. Click **Save from Your Browser…** at the foot of the box, or in **Settings → Links**, and then **Copy the Bookmark**.
2. Make a new bookmark in your browser and paste what you copied as its address.
3. Click the bookmark on any page.

The box opens with the page's address and title. If you had selected some words, they are put in the note. Nothing is saved until you press Save. The browser may ask whether it can open Russ.MD.

The bookmark has not yet been tried in Safari or Chrome. Some sites may not let a bookmark like this run. Copy the address and press `⌃⌥L` on those.

## What a site is asked

A page is asked once for its title, description and picture. That happens when you paste an address into the box, and otherwise when you save. No cookies are sent. An address on your own network, or one that seems to hold a key or a password, is saved without asking.

If the site does not answer, the card has the name of the site and no picture. **Fetch Again** in its details asks once more.

## Details

Select a card with the arrow keys and press `space`, or right-click it, to see its details. You can change the title, description, tags and collection there, and write a note about the page. Changes are saved as you make them.

`⌘⌫` moves a link to the Trash, and `⌘Z` brings it back.

## Collections

A collection is a group of links. Click `+` beside the collections to make one, and drag cards on to it. You can also drag one collection on to another to put it inside. Links in no collection are under **Unsorted**.

Right-click a collection to rename it or to give it an icon, a colour and a description. **Move to Trash** takes its links with it, and `⌘Z` brings it all back.

Collections are along the top of the page. To have them in the sidebar, where Folders is, go to **Settings → Links**.

## Finding a link

- `⌘F` on the Links page searches titles, descriptions, addresses, tags and your own notes.
- `⌘K` offers links as well as notes. Choosing one opens the page.
- Links and notes share [tags](finding-and-linking.md#tags). A tag in the sidebar lists both, and so does a search for `#tag` with `⇧⌘F`. Any other search with `⇧⌘F` is of your notes only.

The buttons at the top of the page sort the links and switch between cards and a list. The slider makes the cards larger or smaller.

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
```

An ordinary note in that folder is still a note, and is listed with the others. **Settings → Links** can change the folder's name. That moves nothing: links in the old folder become ordinary notes.

Links are left out of All notes, Todo and Explore, and cannot be reached with a wiki link. [From a terminal](from-a-terminal.md) does not show them. An [AI assistant](ai-assistants.md) you have given access can find and read them, and a collection can be made private as any folder can.
