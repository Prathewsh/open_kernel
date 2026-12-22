// The shell calls _start for each event. Keep state at the low end of the
// private user stack so that the scheduler can run between interactions.
typedef unsigned long U;
typedef unsigned int Color;
#include "terminal.h"
typedef struct {
    int page, length, status, file, first;
    char note[477], name[34], preview[477];
    Terminal terminal;
} State;
_Static_assert(sizeof(State) < 12288, "reserve 4 KiB of call stack");
#define S ((State *)0x200000009000UL)
#define INK 0x222442
#define WHITE 0xffffff
#define MUTED 0x646883
#define ACCENT 0x6250ce
#define PAPER 0xfafaff

static U call(U number, U a, U b, U c, U d) {
    register U last asm("r10") = d;
    asm volatile("int $0x80" : "+a"(number) : "D"(a), "S"(b), "d"(c), "r"(last) : "memory", "cc");
    return number;
}
static U pair(int x, int y) { return (U)(unsigned)x << 32 | (unsigned)y; }
static void box(int x, int y, int w, int h, Color color, int r) {
    if (w > 0 && h > 0)
        call(5, pair(x, y), pair(w, h), color, r);
}
static int length(const char *s) {
    int n = 0;
    while (s[n])
        ++n;
    return n;
}
static void label(int x, int y, const char *s, Color color, int scale) {
    call(6, (U)s, length(s), pair(x, y), pair(scale, color));
}
static void number(int x, int y, U value, Color color, int scale) {
    char buf[24];
    int n = 23;
    buf[n] = 0;
    do {
        buf[--n] = '0' + value % 10;
        value /= 10;
    } while (value);
    label(x, y, buf + n, color, scale);
}
static Color mix(Color a, Color b, int k, int n) {
    Color result = 0;
    for (int i = 0; i < 24; i += 8)
        result |= ((((a >> i) & 255) * (n - k) + ((b >> i) & 255) * k) / n) << i;
    return result;
}
static void landscape(int w, int h) {
    for (int i = 0; i < h; i++) {
        Color c = i < h / 2 ? mix(0x454295, 0xec8297, i, h / 2)
                            : mix(0xec8297, 0xffc884, i - h / 2, h / 2);
        box(0, i, w, 1, c, 0);
    }
    for (unsigned i = 1; i < 95; i++) {
        unsigned k = i * 2654435761U;
        box(k % w, 36 + (k >> 13) % (h / 3), 1 + i % 2, 1 + i % 2, 0xffd8cf, 0);
    }
    int r = h / 11;
    box(w * 84 / 100 - r, h * 42 / 100 - r, 2 * r, 2 * r, 0xffdfab, r);
    // Piecewise ridgelines with a receding warm-to-cool palette.
    const unsigned char peaks[] = {47, 41, 52, 46, 57, 48, 46, 41, 53, 49, 54, 48, 55,
                                   56, 60, 52, 62, 69, 61, 53, 55, 62, 66, 59, 54, 51,
                                   63, 68, 72, 69, 73, 78, 66, 68, 75, 72, 66, 69, 62,
                                   76, 79, 85, 81, 87, 82, 89, 83, 80, 76, 81, 75, 70};
    const Color colors[] = {0xad5792, 0x764b92, 0x443a78, 0x242754};
    for (int layer = 0; layer < 4; layer++) {
        for (int x = 0; x < w; x += 2) {
            int i = x * 12 / w + layer * 13, t = x * 12 % w;
            int y = (peaks[i] * (w - t) + peaks[i + 1] * t) * h / (w * 100);
            box(x, y, 2, h - y, colors[layer], 0);
        }
    }
}
static void icon(int x, int y, int id) {
    const Color colors[] = {0x8066ee, 0x409bea, 0xf3af45, 0x353958};
    box(x, y, 42, 42, colors[id], 11);
    if (id == 0) {
        for (int i = 0; i < 4; i++)
            box(x + 10 + i % 2 * 13, y + 10 + i / 2 * 13, 10, 10, WHITE, 3);
    } else if (id == 1) {
        box(x + 7, y + 10, 13, 8, 0xc8efff, 3);
        box(x + 7, y + 14, 28, 18, WHITE, 3);
        box(x + 7, y + 18, 28, 14, 0xbdefff, 3);
    } else if (id == 2) {
        box(x + 10, y + 7, 22, 28, WHITE, 3);
        for (int j = 0; j < 3; j++)
            box(x + 14, y + 14 + 6 * j, 14 - j * 2, 2, 0xdf9953, 0);
    } else
        label(x + 13, y + 12, ">_", WHITE, 1);
}
static void dock(int w, int h) {
    int left = w / 2 - 150;
    box(left, h - 90, 300, 78, 0x171936, 21);
    for (int i = 0; i < 4; i++) {
        int x = left + 21 + i * 72;
        icon(x, h - 82, i);
        const char *name = i == 0 ? "System" : i == 1 ? "Files" : i == 2 ? "Notes" : "Terminal";
        label(x + 21 - length(name) * 4, h - 37, name, WHITE, 1);
        if (i == S->page)
            box(x + 14, h - 19, 14, 3, 0xbfb0ff, 1);
    }
}
static int readfile(const char *name, char *out) {
    long n = call(3, (U)name, length(name), (U)out, 476);
    if (n < 0)
        n = 0;
    out[n] = 0;
    return n;
}
static int filename(int i) {
    long n = call(10, i, 0, (U)S->name, 34);
    if (n < 0)
        n = 0;
    S->name[n] = 0;
    return n;
}
static void lines(int x, int y, const char *text, int cols, int rows) {
    for (int i = 0; text[i] && i < cols * rows; i += cols) {
        int n = length(text + i);
        call(6, (U)(text + i), n < cols ? n : cols, pair(x, y + 18 * i / cols), pair(1, INK));
        if (n <= cols)
            break;
    }
}
#include "terminal.inc"
static void window(int x, int y, int w, int h) {
    box(x + 4, y + 9, 560, 320, 0x3c305f, 18);
    if (S->page == 3) {
        draw_terminal(x, y);
        return;
    }
    box(x, y, 560, 320, PAPER, 18);
    box(x, y, 560, 46, 0xe6e7f4, 16);
    box(x, y + 24, 560, 22, 0xe6e7f4, 0);
    box(x + 17, y + 16, 14, 14, 0xfb696d, 7);
    label(x + 43, y + 15, "Close", MUTED, 1);
    label(x + 236, y + 15, S->page == 0 ? "System" : S->page == 1 ? "Files" : "Notes", INK, 1);
    if (S->page == 0) {
        icon(x + 28, y + 74, 0);
        label(x + 90, y + 68, "Open Os", INK, 2);
        label(x + 91, y + 104, "open_kernel 0.1.0   /   x86_64   /   UEFI", MUTED, 1);
        box(x + 28, y + 144, 504, 108, 0xeeedfc, 12);
        label(x + 46, y + 160, "Desktop", MUTED, 1);
        label(x + 244, y + 160, "User mode  /  Ring 3", ACCENT, 1);
        label(x + 46, y + 190, "Display", MUTED, 1);
        number(x + 244, y + 190, w, INK, 1);
        label(x + 288, y + 190, "x", INK, 1);
        number(x + 308, y + 190, h, INK, 1);
        label(x + 46, y + 220, "Heap used (KiB)", MUTED, 1);
        number(x + 244, y + 220, call(9, 0, 0, 0, 0) / 1024, INK, 1);
        label(x + 30, y + 276, "1 System     2 Files     3 Notes     4 Terminal", MUTED, 1);
    } else if (S->page == 1) {
        label(x + 24, y + 62, "/disk", INK, 2);
        label(x + 320, y + 72, "Preview", MUTED, 1);
        box(x + 300, y + 100, 236, 196, 0xeeedfc, 10);
        int any = 0;
        for (int i = 0; i < 7 && filename(S->first + i); i++) {
            any = 1;
            if (S->first + i == S->file) {
                box(x + 16, y + 100 + i * 27, 274, 26, 0xdedbff, 6);
                readfile(S->name, S->preview);
                lines(x + 314, y + 114, S->preview, 26, 9);
            }
            label(x + 24, y + 105 + i * 27, S->name, INK, 1);
        }
        if (!any)
            label(x + 24, y + 119, "Save a note to get started.", MUTED, 1);
        label(x + 140, y + 72, "< Prev   Next >", ACCENT, 1);
    } else {
        label(x + 24, y + 62, "/disk/note", INK, 1);
        box(x + 406, y + 54, 130, 32, ACCENT, 8);
        label(x + 422, y + 62, "Save (Enter)", WHITE, 1);
        box(x + 20, y + 94, 520, 171, 0xfff2cf, 9);
        lines(x + 34, y + 105, S->note, 61, 8);
        if (S->length < 476)
            box(x + 34 + (S->length % 61) * 8, y + 105 + S->length / 61 * 18, 2, 16, ACCENT, 0);
        label(x + 24, y + 282,
              S->status == 1    ? "Saved to disk"
              : S->status == -1 ? "Save failed"
              : S->status == 2  ? "Unsaved changes"
                                : "Type a note. Tab switches apps.",
              MUTED, 1);
    }
}
static void draw_clock(int w) {
    box(w - 64, 9, 40, 16, 0x1c1b39, 0);
    U t = call(8, 0, 0, 0, 0);
    char clock[6] = {'0' + t / 600, '0' + t / 60 % 10, ':', '0' + t % 60 / 10, '0' + t % 10, 0};
    label(w - 64, 9, clock, WHITE, 1);
}

__attribute__((noreturn, section(".text.entry"))) void _start(U event) {
    U size = call(4, 0, 0, 0, 0);
    int w = size >> 32, h = (unsigned)size, x = (w - 560) / 2, y = (h - 320) / 2 - 26;
    int click = event >> 63, mx = (event >> 32) & 0x7fffffff, my = (unsigned)event;
    int key = click ? 0 : event;
    int page = S->page;
    if (w < 600 || h < 480 || key == 27)
        goto exit;
    if (event == 256) {
        draw_clock(w);
        goto yield;
    }
    if (event == 257)
        receive_output();
    else if (!event) {
        landscape(w, h);
    } else if (click && my >= h - 86 && my < h - 14 && mx >= w / 2 - 144 && mx < w / 2 + 144) {
        page = (mx - w / 2 + 144) / 72;
    } else if (click && mx >= x + 10 && mx < x + 90 && my >= y + 10 && my < y + 39) {
        page = -1;
        landscape(w, h);
    } else if (key == 9)
        page = (page + 1) % 4;
    else if (page == 3 && !click) {
        int action = edit(key);
        if (action == 2)
            call(0, 2, 0, 0, 0);
        if (action == 1) {
            page = -1;
            landscape(w, h);
        }
    } else if (page != 2 && key >= '1' && key <= '4')
        page = key - '1';
    else if (page == 2) {
        if (key == 13 || (click && mx >= x + 406 && mx < x + 536 && my >= y + 54 && my < y + 86)) {
            S->status = call(7, (U)S->note, S->length, 0, 0) == 0 ? 1 : -1;
        } else if (key == 8 && S->length) {
            S->note[--S->length] = 0;
            S->status = 2;
        } else if (key >= 32 && key < 127 && S->length < 476) {
            S->note[S->length++] = key;
            S->note[S->length] = 0;
            S->status = 2;
        }
    } else if (page == 1 && click) {
        if (mx >= x + 16 && mx < x + 290 && my >= y + 100 && my < y + 289) {
            int index = S->first + (my - y - 100) / 27;
            if (filename(index))
                S->file = index;
        }
        if (my >= y + 60 && my < y + 94) {
            if (mx >= x + 140 && mx < x + 200 && S->first >= 7)
                S->first -= 7;
            if (mx >= x + 200 && mx < x + 270 && filename(S->first + 7))
                S->first += 7;
            S->file = S->first;
        }
    }
    if (page == 2 && S->page != 2 && S->status != 2 && S->status != -1) {
        S->length = readfile("note", S->note);
        S->status = 0;
    }
    S->page = page;
    box(0, 0, w, 34, 0x1c1b39, 0);
    label(18, 9, "Open Os", WHITE, 1);
    label(144, 9,
          page < 0    ? "Desktop"
          : page == 0 ? "System"
          : page == 3 ? "Terminal"
          : page == 1 ? "Files"
                      : "Notes",
          0xc9c2ff, 1);
    draw_clock(w);
    if (page >= 0)
        window(x, y, w, h);
    dock(w, h);
yield:
    call(0, 0, 0, 0, 0);
exit:
    call(0, 1, 0, 0, 0);
    __builtin_unreachable();
}
