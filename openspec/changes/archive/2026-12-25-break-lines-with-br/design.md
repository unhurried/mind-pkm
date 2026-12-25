# Design

## Context

The live region shows a `Display`: the block's rendered text with the Markdown of the elements touching the cursor, and a map between shown and source offsets. A `<br>` is a `Break` inline; revealed, it is pushed as its source only. Table cells use the same `Display`.

## Goals / Non-Goals

**Goals:** the behavior in the spec delta, in blocks and cells alike.

**Non-Goals:** rewriting existing newlines, changing the source mode or the rendering of inactive blocks, word-wise deletion of a tag.

## Decisions

- **A separate `Look::Wrap` unit after a revealed tag**, holding a `\n` with an empty source at the tag's end. Alternative: make the text widget break after the tag. That would put source knowledge in the layout. A look of its own keeps it apart from real breaks with an empty source, which `to_shown` must not skip.
- **Offsets around the wrap.** The tag's end is shown after the wrap. The shown position before the wrap maps to the tag's start, so that Up, End and a press there stay on the tag's line; Left steps over the wrap.
- **Whether `<br>` is read as a tag is asked from the parser** (parse the edited text and look for inline HTML at the insert), which covers code spans, math, link addresses and escapes without listing them.
- **Whole-tag deletion lives in the live region's Backspace / Delete**, which both blocks and cells go through. A deletion confined to a shown tag is exempt from the rule that removes an element left without content, which until now took the whole tag for one character.

## Risks / Trade-offs

- A marker typed after Shift+Enter (`- `, `# `, a setext underline) no longer makes a block, as the text stays on one source line. This is intended.
- A press right after a revealed `>` puts the cursor before the tag, as that screen position has no source offset of its own.
