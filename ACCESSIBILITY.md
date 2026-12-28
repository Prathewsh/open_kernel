# Accessibility

This document covers the current display, scaling, input and readability features available in Open Os.

## Display resolution and HiDPI

- **Physical resolution:** press **3** in the UEFI boot menu and select a mode offered by the firmware. The default request is 1920×1080. Firmware mode changes happen before the kernel starts.
- **Desktop size and UI zoom:** use **right-click → Display settings** after booting. These change layout and scale, while the physical mode stays fixed. Unsupported combinations are disabled to keep at least a 600×480 workspace.
- **Zoom levels:** choose 100%, 125%, 150% or 200% zoom. **Undo** restores the previous choice, **Reset** restores native size at its recommended UI scale, and **Back** returns to the context menu.
- **4K preview:** choose **3840×2160** in the boot menu when available. The desktop starts at **200%**, giving a 1920×1080 logical workspace with higher-resolution glyphs. Other common modes default to 100%.
- **Recovery:** Undo restores the previous setting; Reset and Restore default display return to the hardware mode's recommended scale. Esc from Display settings returns to the context menu; Esc again dismisses it.

QEMU window zoom is independent of guest UI zoom. Enlarging a 1080p VM window cannot add text detail. Use the 4K/200% path to test HiDPI rendering, and see [display quality and physical hardware](docs/hardware.md) for the remaining platform requirements.

## Text and fonts

- UI text uses font atlases rasterized at 16, 20, 24 and 32 pixels (and matching heading sizes), selected for the physical pixel density.
- The desktop uses [Ubuntu Light](assets/fonts/UFL.txt) for controls and [Hack](assets/fonts/Hack-Regular.txt) for fixed-width text, Terminal and the full-screen shell.
- The build rasterizes printable ASCII from `epaint_default_fonts` into antialiased masks, blended using integer arithmetic.
- Shapes, text and wallpaper render directly into the native framebuffer; the desktop bitmap is not enlarged.

## Keyboard navigation

- **Applications menu:** press the Windows key to open or dismiss it. Type to search all apps; use Left/Right, Home/End, Backspace and Delete to edit the query. Up/Down selects a result; Enter launches it. Tab switches between results and categories. Esc dismisses the menu.
- **Windows:** press Tab to cycle through apps.
- **Files:** press Enter to open or edit, Up or Backspace to go to the parent folder, and Esc to discard an edit.
- **Terminal:** Up/Down recalls the last 12 commands, Left/Right and Home/End move the cursor, Backspace/Delete remove characters, and Page Up/Page Down page through up to 96 rows of scrollback.
- **Full-screen shell:** with menus and dialogs closed, press **Esc** or type in the host serial terminal to switch to the full-screen shell.

## Pointer and cursor

- The software cursor is 30×30 pixels with its click hotspot aligned.
- Roll the mouse wheel over a scrollable window or pane without moving keyboard focus.
- Drag any window edge or corner to resize; drag the title bar to move.
