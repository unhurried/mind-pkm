# image-view Specification

## Purpose
Looking at the images of a page closely and acting on them: enlarging, copying, and choosing their display size and border.

## Requirements

### Requirement: Clicking an image enlarges it
Clicking an image shown in the page view, in a rendered block or in the block being edited, SHALL show it over the whole editor window on a shade, without moving the cursor or scrolling the page. Dragging from an image onto another block SHALL still select blocks, and Shift+click SHALL still extend a selection. Ctrl+click on a linked image SHALL follow the link instead. An image written in a table cell is not covered.

#### Scenario: Enlarging a screenshot
- **WHEN** the cursor is in the first paragraph and an image further down is clicked
- **THEN** the image is shown over the window and the cursor stays in the first paragraph

#### Scenario: An image whose Markdown is shown
- **WHEN** the cursor is inside an image's Markdown and the image shown below it is clicked or right-clicked
- **THEN** it is enlarged or its menu opens, as for any image

#### Scenario: Dragging from an image
- **WHEN** the button is pressed on an image and dragged onto the next block
- **THEN** both blocks are selected and nothing is enlarged

#### Scenario: A linked image
- **WHEN** `[![logo](logo.png)](Other.md)` is Ctrl+clicked
- **THEN** `Other.md` opens in an editor window

### Requirement: The enlarged view
The enlarged image SHALL first fit the window, a smaller image at its original size. The mouse wheel SHALL zoom it around the pointer and dragging SHALL move it. A caption SHALL give its file name, original size in pixels and current percentage. Esc, the × button or a click outside the image SHALL close the view, giving the keyboard back to the page. While it is open, keys SHALL NOT edit the page.

#### Scenario: A large image
- **WHEN** a 2000×1000 image is enlarged in a window 1000 pixels wide
- **THEN** the whole image is visible and the caption gives `2000×1000` and a percentage below 100

#### Scenario: Zooming in
- **WHEN** the wheel is turned up over the enlarged image
- **THEN** it grows and the point under the pointer stays under it

#### Scenario: Closing with Escape
- **WHEN** Esc is pressed while an image is enlarged and then `x` is typed
- **THEN** the view is closed and `x` is typed where the cursor was

### Requirement: Image menu
Right-clicking a shown image SHALL open a menu with Enlarge Image, Copy Image, Edit Source, Add Border (Remove Border when it has one) and the display sizes 25%, 33%, 50%, 67%, 80%, 100%, 150% and 200%, the image's own marked. It SHALL leave the cursor where it is. Inside a selection of whole blocks the Paragraph commands SHALL be shown instead.

#### Scenario: Editing the source
- **WHEN** Edit Source is chosen on an image
- **THEN** the cursor is at the image and its source is shown

### Requirement: Copying an image
Copy Image SHALL put the image on the clipboard as a bitmap at its original resolution, whatever its display size, without the border. An SVG image SHALL be drawn at its own size and an animated image SHALL give its first frame. A failure SHALL be reported in a dialog.

#### Scenario: Copying a shrunk image
- **WHEN** a 1920×1080 image shown at 25% is copied
- **THEN** the clipboard holds a 1920×1080 bitmap

### Requirement: Choosing the display size
Choosing a display size SHALL write the image as `<img src="..." alt="..." style="zoom:N%;" />`, keeping its other attributes, the title and a border, and dropping `width` and `height`. At 100% without a border or other attributes it SHALL be written `![alt](src "title")` again. Each choice SHALL be one undoable change.

#### Scenario: Half size
- **WHEN** 50% is chosen on `![map](Trip.assets/map.png)`
- **THEN** the page holds `<img src="Trip.assets/map.png" alt="map" style="zoom:50%;" />`

#### Scenario: Back to the original size
- **WHEN** 100% is then chosen
- **THEN** the page holds `![map](Trip.assets/map.png)`

### Requirement: Toggling the border
Add Border and Remove Border SHALL add and remove `border:1px solid black;` in the image's style, keeping its size, as one undoable change.

#### Scenario: Border on a shrunk image
- **WHEN** Add Border is chosen on an image at 50%
- **THEN** its style is `zoom:50%; border:1px solid black;`

### Requirement: Rewriting keeps the text around the image
Where writing an image as `<img>` alone on a line would turn the lines after it into HTML, an empty line SHALL be added after it, within the same quote or list item.

#### Scenario: A caption on the next line
- **WHEN** 50% is chosen on the image of `![a](a.png)` / `**Caption**`
- **THEN** `Caption` is still shown in bold below the image
