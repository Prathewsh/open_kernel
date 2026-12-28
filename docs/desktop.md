# Desktop Guide

The bootloader requests 1920×1080 and falls back to the firmware display mode. The desktop needs at least 600×480. The Manjaro-inspired desktop keeps the original wallpapers and uses dark controls and a compact bottom panel. The panel contains Applications, app switches, the wallpaper toggle and clock. Click **Dark mode** or **Light mode** to switch between the original wallpapers.

| Action | How to do it |
| --- | --- |
| Launch an app | Click **Applications** or press the Windows key, then select System, Files, Notes, Terminal or Browser. Type to search all apps by name or terms such as console, file manager or settings. Use Left/Right, Home/End, Backspace and Delete to edit the query. Up/Down selects a result; Enter launches it. Tab switches between results and categories. Click a category to browse it. Click outside, press the Windows key or press Esc to dismiss the menu. |
| Desktop shortcuts | With all windows hidden, click **File System** to open Files or **System** to inspect the running OS. |
| Switch windows | Click a visible part of a window, use its taskbar icon or press Tab to cycle through apps. |
| Move a window | Drag its title bar. Each app remembers its position for the desktop session. |
| Resize a window | Drag any edge or corner. Each app remembers its size. Files, Notes and Browser reflow; Terminal updates its columns and visible rows while retaining history and drafts. |
| Hide or restore | Click the active taskbar icon to hide the window. Click the icon again to bring it back. |
| Scroll | Roll the wheel over a scrollable window or pane. Keyboard focus stays where it is. |
| Display size and zoom | Right-click an empty area and choose **Display settings**. The native size is shown explicitly (normally **1920 x 1080**). Choose a desktop size or 100%, 125%, 150% or 200% zoom. **Undo** restores the previous choice, **Reset** restores native size at its recommended UI scale, and **Back** returns to the context menu. |
| Refresh desktop | Right-click an empty area and choose **Refresh**. This redraws the desktop without closing apps or changing display settings. |
| Restart or shut down | Save edits, open **Applications**, choose **Restart** or **Shut down**, then confirm. |

Desktop size and zoom apply immediately for the session and preserve open windows and drafts. These controls change logical layout coordinates. Shapes, text and wallpaper render directly into the native framebuffer; the desktop bitmap is not enlarged. 4K boots default to 200% UI scale, with 100% used below that threshold. The physical video mode is selected at boot, not changed by desktop scaling. Returning to the full-screen shell resets desktop scaling.

![Current Display settings showing hardware resolution, desktop size, UI zoom and recovery controls](../display.png)

## Files and Notes

**Files** opens at `/disk`. Try creating a document and reading it from Terminal.

1. Click **Folder +**, type `docs` and press Enter. Select the folder and click **Open**.
2. Click **File +**, type `hello.txt` and press Enter. Select the new file and press Enter to edit it.
3. Type a message and click **Save**. In the editor, Enter inserts a line break and Esc discards the edit.
4. Open **Terminal** and run `cat /disk/docs/hello.txt`. Try the same command after a restart to check persistence.

Select an item to preview or rename it. **Up** or Backspace goes to the parent folder. The directory list, preview and text editor scroll independently under the pointer.

Use **Cut** to move a file or folder, or **Copy** to duplicate a file. Open the destination and choose **Paste**. You can change the name before confirming. Paste refuses to overwrite an existing item. **Delete** asks for confirmation and only removes empty folders or individual files.

**Notes** is a shortcut to `/disk/note`. Type a note and press Enter or click **Save**. Enter `run /bin/note` in Terminal to read it.

## DuckDuckGo and EXE downloads

![Current text-only Browser displaying offline demonstration results](../browser.png)

Start with `./run.sh`. Click **Applications → Browser**, click Browser on the taskbar or press **5** from System. Type a query in the search bar and press Enter or click **Search**. Click a result to open its reading view. Use **Back** and **Forward** for history, and the wheel or **Next** and **Previous** to scroll. Click the address field to replace its contents. You can also enter a full HTTPS URL.

The browser displays text and links in a graphical window. It keeps up to 12 history entries and shows a limited excerpt of long pages.

For optional shell access, try `web rust language` to search DuckDuckGo or `web https://example.org` to open a page. Follow a numbered link with `web 1`. Use `next` and `prev` to read more of the current page. Use `search 42` for a numeric query.

The browser uses a Python helper on the host over QEMU COM2. The helper sends searches to DuckDuckGo Lite and fetches public HTTPS pages over IPv4. It reads up to 512,000 bytes per page. Requests pause the shell until completion or timeout. Pages display as ASCII text without scripts, forms or images.

Use `download 2` for link 2 or `download https://example.org/program.exe` with a real EXE URL. The 24 KiB maximum and single RAM file keep downloads within the kernel heap budget. Run it with `run /home/download.exe`. Remove it with `rm /home/download.exe` before downloading another. Rebooting clears it.

The guest interprets a small subset of import-free x64 PE32+ programs. It supports 32-bit register moves, arithmetic, comparisons, short jumps and returning an exit code in EAX. Execution stops after 100,000 instructions. Windows APIs, memory operands, installers and typical Windows applications are unsupported. The bundled ELF allowlist still applies to native execution.

## Terminal

![Current Terminal on the original dark wallpaper showing system information, driver capabilities and sample disk files](../terminal.png)

Open **Terminal** from Applications or the taskbar, or press **4** from System. At a 1920×1080 logical workspace the window opens with 120 columns and 30 rows. Drag its borders to change the visible rows and columns; the current terminal buffer supports up to 120 columns. Green toggles the taller layout. Red and yellow hide the window and preserve the session.

| Control | Action |
| --- | --- |
| Enter | Run a command of up to 128 characters |
| Up / Down | Recall the last 12 commands |
| Left / Right, Home / End | Move the text cursor |
| Backspace / Delete | Remove a character |
| Mouse wheel | Scroll three output rows per tick |
| Page Up / Page Down | Page through up to 96 rows of scrollback |
| `clear` | Clear the window and scrollback |
| `exit` | Hide Terminal and stay on the desktop |

Try `help` for the command list, `sysinfo` for the system summary or `ls /bin` to see bundled programs. Use `run /bin/hello` to launch a user program and `run /bin/ticks` to read the timer.

## Full-screen shell

Save your work before leaving the desktop. With menus and dialogs closed, press **Esc** or type in the host serial terminal to switch to the full-screen shell. This ends the desktop session, including unsaved drafts, window positions and sizes. Type `desktop` to start a new session. The launcher records COM1 output in `serial.log`.

<details>
<summary>Full-screen shell in QEMU</summary>

![Current full-screen shell showing system information, registered drivers and detected PCI devices](../qemu_window.png)

</details>
