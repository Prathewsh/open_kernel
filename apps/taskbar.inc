static const char *app_name(int id) {
    return id == 0   ? "System"
           : id == 1 ? "Files"
           : id == 2 ? "Notes"
           : id == 3 ? "Terminal"
                     : id == 4 ? "Browser" : "Desktop";
}
static void raise_window(int page) {
    int n = 0;
    for (int i = 0; i < S->count; i++)
        if (S->order[i] != page)
            S->order[n++] = S->order[i];
    S->order[n++] = page;
    S->count = n;
}
static void desktop_marks(void) {
    icon(30, 26, 1);
    centered(51, 76, "File System", WHITE);
    icon(30, 118, 0);
    centered(51, 168, "System", WHITE);
}
static int matches(const char *name) {
    for (int i = 0; name[i]; i++) {
        int j = 0;
        while (S->search[j] && name[i+j] &&
               (name[i+j] | 32) == (S->search[j] | 32)) j++;
        if (!S->search[j]) return 1;
    }
    return !S->search[0];
}
static int menu_app(int slot) {
    const int order[] = {3, 1, 4, 2, 0};
    for (int i = 0; i < 5; i++) {
        int id = order[i];
        if (!S->search[0] && S->category == 2 && id != 1 && id != 2) continue;
        if (!S->search[0] && S->category == 3 && id != 4) continue;
        if (!S->search[0] && S->category == 4 && id != 2) continue;
        if (!S->search[0] && S->category == 5 && id != 0 && id != 3) continue;
        const char *keywords[] = {"settings preferences hardware about", "file manager folders explorer", "text editor documents", "command line console shell", "web internet search"};
        if ((!S->search[0] || matches(app_name(id)) || matches(keywords[id])) && slot-- == 0) return id;
    }
    return -1;
}
static void taskbar(int w, int h) {
    box(0, h - 44, w, 44, 0x1c2427, 0);
    box(0, h - 44, w, 1, 0x425252, 0);
    box(0, h - 43, 128, 43, S->menu ? 0x304c47 : 0x253336, 0);
    // Three upright bars echo the reference's geometric launcher mark.
    box(12, h - 33, 6, 24, ACCENT, 0);
    box(21, h - 33, 6, 6, ACCENT, 0);
    box(21, h - 24, 6, 15, ACCENT, 0);
    box(30, h - 33, 6, 24, ACCENT, 0);
    label(48, h - 29, "Applications", WHITE, 1);
    for (int i = 0; i < 5; i++) {
        int x = 136 + i * 64;
        if (i == S->page) box(x, h - 42, 60, 40, 0x3c4c4e, 0);
        centered(x + 30, h - 29, app_name(i), WHITE);
        for (int j = 0; j < S->count; j++)
            if (S->order[j] == i)
                box(x + 8, h - 4, 44, 2, i == S->page ? ACCENT : MUTED, 0);
    }
    if (w >= 700) {
        box(w - 190, h - 37, 104, 30, 0x30403f, 2);
        centered(w - 138, h - 29, S->dark ? "Light mode" : "Dark mode", WHITE);
    }
    draw_clock(w, 1);
}
static int menu_top(int h) { return h > 506 ? h - 506 : 0; }
static int menu_height(int h) { return h > 506 ? 462 : h - 44; }
static int menu_footer(int h) { return h > 506 ? 420 : h - 70; }
static void start_menu(int h) {
    int y = menu_top(h), footer = menu_footer(h);
    box(0, y, 440, menu_height(h), 0x1c2427, 0);
    box(1, y + 1, 438, 1, 0x465958, 0);
    box(16, y + 15, 28, 28, ACCENT, 14);
    centered(30, y + 21, "O", WHITE);
    label(56, y + 21, "Open Os", WHITE, 1);
    label(330, y + 21, "Desktop", MUTED, 1);
    if (S->power) {
        label(20, y + 110, S->power == 1 ? "Restart this computer?" :
              S->power == 2 ? "Shut down this computer?" : "Power action unavailable.", WHITE, 1);
        label(20, y + 150, "Unsaved changes will be lost.", MUTED, 1);
        button(16, y + footer, 192, "Cancel", 0);
        if (S->power != 3) button(220, y + footer, 204, S->power == 1 ? "Restart" : "Shut down", 1);
        return;
    }
    box(10, y + 56, 420, 28, ACCENT, 14);
    box(11, y + 57, 418, 26, 0x303e41, 13);
    label(23, y + 62, S->search[0] ? S->search : "Search applications...", WHITE, 1);
    if (!S->menu_focus) {
        int cursor_x = 23;
        for (int i = 0; i < S->search_cursor; i++) cursor_x += 8;
        /* Fixed-width query keeps insertion position aligned with the caret. */
        if (S->search[0]) {
            box(16, y + 59, 408, 22, 0x303e41, 0);
            mono(23, y + 62, S->search, WHITE, 1);
        }
        box(cursor_x, y + 63, 1, 15, ACCENT, 0);
    }
    box(8, y + 94, 252, 310, 0x252f32, 0);
    const char *descriptions[] = {"System information", "Browse the file system", "Write a note", "Use the command line", "Browse the web"};
    for (int slot = 0; slot < 5; slot++) {
        int id = menu_app(slot);
        if (id < 0) break;
        int top = y + 100 + slot * 60;
        if (slot == S->menu_selected) box(10, top - 2, 248, 54, S->menu_focus ? 0x33423f : 0x28574d, 3);
        icon(16, top, id);
        label(70, top + 3, app_name(id), WHITE, 1);
        label(70, top + 24, descriptions[id], MUTED, 1);
    }
    if (menu_app(0) < 0) label(22, y + 116, "No applications found", MUTED, 1);
    const char *categories[] = {"Favorites", "All Applications", "Accessories", "Internet", "Office", "System"};
    for (int i = 0; i < 6; i++) {
        int top = y + 94 + i * 35;
        if (!S->search[0] && S->category == i) box(270, top, 160, 30, ACCENT, 2);
        label(282, top + 7, categories[i], WHITE, 1);
    }
    button(16, y + footer, 192, "Restart", 0);
    button(220, y + footer, 204, "Shut down", 1);
}
