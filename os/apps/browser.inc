#define B (&S->browser)
static int browser_visible(Frame f) { return (f.h - 162) / 98; }
static int browser_scroll(Frame f, int delta) {
    int last = B->count - browser_visible(f);
    B->scroll = clamp(B->scroll + delta, 0, last > 0 ? last : 0);
    return 1;
}
static void browser_text(int x, int y, const char *s, int limit, Color color) {
    int n = length(s);
    call(6, (U)s, n > limit ? limit : n, pair(x, y), pair(1, color));
}
static void draw_browser(Frame f) {
    int x = f.x, y = f.y, w = f.w, h = f.h;
    shadow(x, y, w, h);
    box(x, y, w, h, PAPER, 10);
    box(x, y, w, 104, 0x303d41, 16);
    box(x, y + 33, w, 71, 0x303d41, 0);
    box(x + 17, y + 16, 14, 14, 0xfb696d, 7);
    label(x + 43, y + 15, "Close", MUTED, 1);
    centered(x + w / 2, y + 15, "Browser  /  DuckDuckGo", INK);
    button(x + 14, y + 57, 48, "Back", 0);
    button(x + 66, y + 57, 68, "Forward", 0);
    int cols = (w - 266) / 8, n = length(B->address);
    box(x + 144, y + 49, w - 248, 42, 0xacc3dd, 18);
    box(x + 145, y + 50, w - 250, 40, 0x1c2629, 17);
    int start = n > cols ? n - cols : 0;
    if (B->selected && n)
        box(x + 156, y + 59, (n - start) * 8 + 4, 22, 0x354c4a, 3);
    if (n)
        mono(x + 158, y + 62, B->address + start, INK, 1);
    else
        label(x + 164, y + 62, "Search or enter an HTTPS address", MUTED, 1);
    box(x + 158 + (n - start) * 8, y + 61, 2, 18, ACCENT, 0);
    box(x + w - 94, y + 50, 80, 40, 0x75cbbd, 17);
    centered(x + w - 54, y + 62, "Search", WHITE);
    resize_grip(x, y, w, h);
    if (B->loading || B->error[0]) {
        browser_text(x + 24, y + 134, B->loading ? "Loading..." : B->error, (w - 48) / 8, INK);
        return;
    }
    if (!B->count) {
        int mid = y + 104 + (h - 104) / 2;
        icon(x + w / 2 - 21, mid - 66, 4);
        label(x + w / 2 - 92, mid - 6, "DuckDuckGo", INK, 2);
        centered(x + w / 2, mid + 42, "Type a search above and press Enter", MUTED);
        return;
    }
    int visible = browser_visible(f);
    for (int i = 0; i < visible && i + B->scroll < B->count; i++) {
        int top = y + 112 + i * 98;
        char *title = B->response + B->offsets[i + B->scroll];
        char *url = title + length(title) + 1, *detail = url + length(url) + 1;
        int limit = (w - 64) / 8;
        browser_text(x + 30, top + 6, title, limit, *url ? 0x59c9b0 : INK);
        if (*url)
            browser_text(x + 30, top + 27, url, limit, 0x147665);
        int line = top + (*url ? 48 : 27);
        browser_text(x + 30, line, detail, limit, MUTED);
        if (length(detail) > limit)
            browser_text(x + 30, line + 18, detail + limit, limit, MUTED);
        box(x + 24, top + 92, w - 48, 1, 0x303d41, 0);
    }
    button(x + 20, y + h - 40, 82, "Previous", 0);
    number(x + 120, y + h - 35, B->scroll + 1, INK, 1);
    label(x + 150, y + h - 35, "of", MUTED, 1);
    number(x + 176, y + h - 35, B->count, INK, 1);
    button(x + w - 100, y + h - 40, 80, "Next", 1);
}
static void browser_send(Frame f, const char *cmd) {
    if ((long)call(11, (U)cmd, length(cmd), 0, 0) < 0)
        return;
    B->loading = 1;
    draw_browser(f);
    call(0, 2, 0, 0, 0);
}
static void browser_receive(void) {
    B->loading = B->error[0] = 0;
    int n = 0;
    while (n < 7168) {
        long got = call(12, n, 0, (U)(B->response + n), 1024);
        if (got <= 0)
            break;
        n += got;
    }
    B->response[n] = 0;
    B->count = B->scroll = 0;
    int field = 0, start = 0;
    for (int i = 0; i < n; i++) {
        if (B->response[i] != '\n')
            continue;
        B->response[i] = 0;
        if (!field && i <= 116)
            copy_line(B->address, B->response);
        if (field && field % 3 == 1 && B->count < 256)
            B->offsets[B->count] = start;
        if (field && field % 3 == 0 && B->count < 256)
            B->count++;
        start = i + 1;
        field++;
    }
    if (!B->count) {
        B->response[127] = 0;
        copy_line(B->error, n ? B->response : "No response");
    }
    B->selected = 1;
}
static void browser_input(Frame f, int key, int click, int x, int y) {
    int n = length(B->address), visible = browser_visible(f);
    if (click && x >= 0 && x < f.w) {
        if (y >= 49 && y < 91) {
            if (x >= f.w - 94)
                key = 13;
            else if (x >= 144)
                B->selected = 1;
            else if (x >= 14 && x < 134)
                browser_send(f, x < 66 ? "gui back" : "gui forward");
        } else if (y >= f.h - 40 && y < f.h - 14) {
            if (x < 102 || x >= f.w - 100)
                browser_scroll(f, x < 102 ? -visible : visible);
        } else if (y >= 112 && y < 112 + visible * 98) {
            int i = B->scroll + (y - 112) / 98;
            if (i < B->count) {
                char *title = B->response + B->offsets[i];
                if (title[length(title) + 1]) {
                    char cmd[] = "gui link 000";
                    cmd[9] += (i / 100);
                    cmd[10] += (i / 10) % 10;
                    cmd[11] += i % 10;
                    browser_send(f, cmd);
                }
            }
        }
    }
    if (key == 13 && n) {
        char cmd[128] = "gui go ";
        copy_line(cmd + 7, B->address);
        browser_send(f, cmd);
    } else if (key == 8 || (key >= 32 && key < 127)) {
        if (B->selected)
            n = 0;
        B->selected = 0;
        if (key == 8) {
            if (n)
                n--;
        } else if (n < 116)
            B->address[n++] = key;
        B->address[n] = 0;
    } else if (key == 512 + 0x49 || key == 512 + 0x51)
        browser_scroll(f, key == 512 + 0x49 ? -visible : visible);
}
#undef B
