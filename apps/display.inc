// Firmware scanout stays native. Desktop size and zoom are reversible compositor settings.
static int recommended_zoom(U native) { return (native >> 32) >= 3200 && (unsigned)native >= 1800 ? 200 : 100; }
static int zoom_at(int row) { return row == 3 ? 200 : 100 + row*25; }
static int resolution_count(U native) { return native == pair(1920, 1080) ? 3 : 4; }
static U resolution_at(U native, int row) {
    if (!row) return native;
    if (native != pair(1920, 1080)) row--;
    return row == 0 ? pair(1920, 1080) : row == 1 ? pair(1600, 900) : pair(1280, 720);
}
static int apply_display(int w, int h, int zoom) {
    if (call(16, 1, pair(w, h), zoom, 0) != 0) return 0;
    S->previous_w = S->display_w; S->previous_h = S->display_h;
    S->previous_zoom = S->zoom;
    S->display_w = w; S->display_h = h; S->zoom = zoom;
    return 1;
}
static void display_option(int y, const char *name, int active, int enabled) {
    int x = S->context_x;
    if (active) box(x + 8, y, 320, 28, 0x28574d, 3);
    label(x + 18, y + 6, active ? "*" : " ", enabled ? ACCENT : MUTED, 1);
    label(x + 40, y + 6, name, enabled ? WHITE : 0x647370, 1);
}
static void display_menu(int w, int h) {
    int cw = S->context == 1 ? 240 : 336, ch = S->context == 1 ? 156 : 424;
    S->context_x = clamp(S->context_x, 0, w - cw - 4);
    S->context_y = clamp(S->context_y, 0, h - ch - 49);
    int x = S->context_x, y = S->context_y;
    box(x + 4, y + 5, cw, ch, 0x172022, 3);
    box(x, y, cw, ch, PAPER, 3);
    if (S->context == 1) {
        label(x + 18, y + 15, "Refresh", WHITE, 1);
        label(x + 18, y + 49, "Open Terminal", WHITE, 1);
        label(x + 18, y + 83, "Display settings  >", WHITE, 1);
        label(x + 18, y + 117, "Restore default display", WHITE, 1);
        return;
    }
    U native = call(16, 0, 0, 0, 0);
    int nw = native >> 32, nh = (unsigned)native;
    label(x + 16, y + 12, "Display settings", WHITE, 1);
    label(x + 16, y + 39, "Hardware:", MUTED, 1);
    number(x + 92, y + 39, nw, WHITE, 1);
    label(x + 130, y + 39, "x", WHITE, 1);
    number(x + 148, y + 39, nh, WHITE, 1);
    label(x + 16, y + 66, "Desktop size (scaled)", MUTED, 1);
    for (int i = 0; i < resolution_count(native); i++) {
        U mode = resolution_at(native, i);
        int rw = mode >> 32, rh = (unsigned)mode;
        int enabled = rw <= nw && rh <= nh && rw * 100 / S->zoom >= 600 && rh * 100 / S->zoom >= 480;
        if (!i) enabled = 1;
        display_option(y + 88 + i * 30, "", rw == S->display_w && rh == S->display_h, enabled);
        Color c = enabled ? WHITE : 0x647370;
        number(x + 40, y + 94 + i * 30, rw, c, 1);
        label(x + 82, y + 94 + i * 30, "x", c, 1);
        number(x + 100, y + 94 + i * 30, rh, c, 1);
        if (!i) label(x + 146, y + 94 + i * 30, "(recommended)", MUTED, 1);
    }
    box(x + 12, y + 212, 312, 1, 0x425252, 0);
    label(x + 16, y + 220, "UI zoom", WHITE, 1);
    const char *zooms[] = {"100%", "125%", "150%", "200%  (HiDPI)"};
    for (int i = 0; i < 4; i++) {
        int zoom = zoom_at(i);
        display_option(y + 236 + i * 30, zooms[i], S->zoom == zoom,
                       S->display_w * 100 / zoom >= 600 && S->display_h * 100 / zoom >= 480);
    }
    button(x + 12, y + 366, 88, "< Back", 0);
    button(x + 110, y + 366, 100, S->previous_zoom ? "Undo" : "No changes", 0);
    button(x + 220, y + 366, 104, "Reset", 1);
    label(x + 16, y + 404, "Hardware resolution is selected at boot.", MUTED, 1);
}
