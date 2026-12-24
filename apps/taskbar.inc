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
static void taskbar(int w, int h) {
    box(0, h - 90, w, 90, 0x171936, 0);
    box(0, h - 90, w, 1, 0x424669, 0);
    box(12, h - 74, 116, 56, S->menu ? ACCENT : 0x31365b, 12);
    for (int i = 0; i < 4; i++)
        box(26 + i % 2 * 13, h - 58 + i / 2 * 13, 11, 11, 0x82cfff, 1);
    label(64, h - 54, "Start", WHITE, 1);
    for (int i = 0; i < 5; i++) {
        int x = w / 2 - 123 + i * 72;
        if (i == S->page)
            box(x - 12, h - 84, 66, 76, 0x33385c, 10);
        icon(x, h - 80, i);
        const char *name = app_name(i);
        centered(x + 21, h - 35, name, WHITE);
        for (int j = 0; j < S->count; j++)
            if (S->order[j] == i)
                box(x + 11, h - 15, 20, 3, i == S->page ? 0x81cdff : 0x888bad, 1);
    }
    if (w >= 700) label(w - 112, h - 54, "Open Os", 0xb3b7d8, 1);
}
static void start_menu(int h) {
    int y = h - 382;
    box(12, y, 352, 284, 0x2c3053, 16);
    box(13, y + 1, 350, 282, PAPER, 15);
    label(32, y + 18, "Open Os", INK, 2);
    if (!S->power)
        button(192, y + 20, 154, "Browser", 1);
    if (S->power) {
        label(32, y + 86,
              S->power == 1   ? "Restart this computer?"
              : S->power == 2 ? "Shut down this computer?"
                              : "Power action unavailable.",
              INK, 1);
        label(32, y + 122, "Unsaved changes will be lost.", MUTED, 1);
        button(32, y + 230, 140, "Cancel", 0);
        if (S->power != 3)
            button(188, y + 230, 150, S->power == 1 ? "Restart" : "Shut down", 1);
        return;
    }
    for (int i = 0; i < 4; i++) {
        int left = 28 + (i % 2) * 164, top = y + 64 + (i / 2) * 70;
        box(left, top, 154, 60, 0xe8eaf8, 10);
        icon(left + 9, top + 9, i);
        label(left + 64, top + 22, app_name(i), INK, 1);
    }
    box(30, y + 211, 314, 1, 0xd0d3e6, 0);
    button(32, y + 230, 140, "Restart", 0);
    button(188, y + 230, 150, "Shut down", 1);
}
