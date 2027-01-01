# Data you can edit

The facts on Murmelbahn about sets and courses are in the files in this folder.
You can change them on github.com. You need a free GitHub account, but no programming.

| File               | What is in it                                                               |
| ------------------ | --------------------------------------------------------------------------- |
| `sets.json`        | One entry per set: group, tags, article numbers, whether it is discontinued |
| `collections.json` | Courses that belong together, in their order                                |
| `courses.json`     | Notes, builders and videos for single courses                               |
| `people.json`      | The people that `courses.json` names                                        |

The pieces of a set are in [`data/sets`](../../data/sets), with one file per set.
To change its name, edit `names` there.

## How to make a change

1. Open the file on github.com and press the pencil at the top right ("Edit this file").
   The first time, GitHub offers to make a copy for you ("Fork this repository"). Accept it.
2. Change the text.
3. Press "Commit changes", write in a few words what you changed, and press "Propose changes".
4. Press "Create pull request", twice. That sends your change to Lars. Nothing on the site changes yet.
5. Wait a few minutes. Checks run by themselves. The first time, Lars has to start them.
   - **Green check:** the files are fine.
   - **Red cross:** something is wrong. Press "Details", open "Check the files in frontend/data" and look for the lines starting with `+`.
     They say what to fix, for example `sets.json, action_twist: there is no tag "powr"`.
     Edit the file again in the same pull request, and the checks start over.
6. Lars looks at it and accepts it. The site shows it after the next update, which Lars starts by hand.

You cannot break the site this way. Nothing goes online before Lars has accepted it.

## Rules for the format

- Texts are in straight quotes: `"PRO"`. Numbers, `true` and `false` have none.
- Entries have a comma between them, but there is none after the last one.
- Spaces and line breaks do not matter.

## Examples

### Mark a set as discontinued

In `sets.json`, find the set and add `"discontinued": true`.
Leave the line out if you are not sure. The site then says nothing about it.

```json
"action_flip": {
  "group": "element",
  "tags": ["classic"],
  "discontinued": true
}
```

### Add a tag to a set

A set can have several tags: `classic`, `pro`, `power`, `skytrax` and `movies`.

```json
"tags": ["skytrax", "movies"]
```

`group` decides where a set is in the list, and there is only one:
`complete` (starter and action sets), `extension`, `element`, `game`, `go` or `advent`.

### Add a collection

In `collections.json`. The first line is the address, here `/collections/my-clocks`.
It may have small letters, digits and dashes. The courses appear in the order of the list.

```json
"my-clocks": {
  "name": { "en": "Clocks", "de": "Uhren" },
  "text": { "en": "Courses that keep time.", "de": "Bahnen, die die Zeit anzeigen." },
  "courses": ["ABCDEFGH12", "ABCDEFGH34"]
}
```

If your German is not good enough, write the English text in both places and say so in the pull request.

The checks cannot tell whether a course code exists, only whether it looks like one.
Please open each course on the site once before you add it.

### Add a note, a builder or a video to a course

In `courses.json`. Every line is optional.

```json
"ABCDEFGH12": {
  "note": "Put the trigger and the starter on the same channel.",
  "by": "example-person",
  "video": "https://youtu.be/abcdefghijk"
}
```

Videos can be on YouTube, Facebook or Instagram. Use the address from "Share", starting with `https://`.

### Add a person

In `people.json`. Courses point to the name in the first line, so the name is written only once.

```json
"example-person": { "name": "Example Person", "link": "https://www.instagram.com/example" }
```

The link is optional. **Only add people who have agreed to be named here.** A nickname is fine.
