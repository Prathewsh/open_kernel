// The shell calls _start for each event. Keep state at the low end of the
// private user stack so that the scheduler can run between interactions.
typedef unsigned long U;
typedef unsigned int Color;
#include "terminal.h"
typedef struct {
    int page, length, status, clock_minute;
    int menu, power, order[5], count;
    struct {
        struct {
            char path[256], data[476];
        } request;
        char dir[256], source[256], clipboard[256], input[33], selected[33], clip_name[33],
            text[477];
        int kind, first, mode, clip, pasting, error, preview_row, editor_back, editor_max;
    } files;
    char note[477];
    Terminal terminal;
    struct {
        char address[117], response[7169], error[128];
        int offsets[256], count, scroll, selected, loading;
    } browser;
    int dark;
    struct {
        int x, y, placed;
    } position[5];
    int dragging, grab_x, grab_y;
} State;
_Static_assert(sizeof(State) < 28672, "reserve 4 KiB of call stack");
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
static void mono(int x, int y, const char *s, Color color, int scale) {
    call(6, (U)s, length(s), pair(x, y), pair(scale, color));
}
// Text style flags above the size select proportional and centered text.
static void label(int x, int y, const char *s, Color color, int scale) {
    call(6, (U)s, length(s), pair(x, y), pair(0x100 | scale, color));
}
static void centered(int x, int y, const char *s, Color color) {
    call(6, (U)s, length(s), pair(x, y), pair(0x301, color));
}
static void number(int x, int y, U value, Color color, int scale) {
    char buf[24];
    int n = 23;
    buf[n] = 0;
    do {
        buf[--n] = '0' + value % 10;
        value /= 10;
    } while (value);
    mono(x, y, buf + n, color, scale);
}
static void icon(int x, int y, int id) {
    const Color colors[] = {0x8066ee, 0x409bea, 0xf3af45, 0x353958, 0x137f98};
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
    } else if (id == 4) {
        box(x+7,y+7,28,28,WHITE,14);
        box(x+9,y+9,24,24,0x137f98,12);
        box(x+15,y+8,12,26,WHITE,6);
        box(x+17,y+10,8,22,0x137f98,4);
        box(x+8,y+20,26,2,WHITE,0);
    } else
        label(x + 13, y + 12, ">_", WHITE, 1);
}
static int readfile(const char *name, char *out) {
    long n = call(3, (U)name, length(name), (U)out, 476);
    if (n < 0)
        n = 0;
    out[n] = 0;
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
static int clamp(int value, int low, int high) {
    return value < low ? low : value > high ? high : value;
}
#include "terminal.inc"
#include "files.inc"
#include "taskbar.inc"
#include "browser.inc"
static void window(int x, int y, int w, int h) {
    box(x + 4, y + 9, 560, 320, 0x3c305f, 18);
    box(x, y, 560, 320, PAPER, 18);
    box(x, y, 560, 46, 0xe6e7f4, 16);
    box(x, y + 24, 560, 22, 0xe6e7f4, 0);
    box(x + 17, y + 16, 14, 14, 0xfb696d, 7);
    label(x + 43, y + 15, "Close", MUTED, 1);
    centered(x + 280, y + 15, app_name(S->page), INK);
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
        label(x + 30, y + 276, "1 System     2 Files     3 Notes     4 Terminal     5 Browser", MUTED, 1);
    } else if (S->page == 1) {
        draw_files(x, y);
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
static void draw_clock(int w, int force) {
    int t = call(8, 0, 0, 0, 0);
    if (!force && S->clock_minute == t)
        return;
    S->clock_minute = t;
    box(w - 64, 9, 40, 16, 0x1c1b39, 0);
    char clock[6] = {'0' + t / 600, '0' + t / 60 % 10, ':', '0' + t % 60 / 10, '0' + t % 10, 0};
    mono(w - 64, 9, clock, WHITE, 1);
}

static Frame frame_for(int page, int w, int h) {
    Frame f =
        page == 3 ? terminal_frame(w, h) : (Frame){(w - 560) / 2, (h - 320) / 2 - 26, 560, 320};
    if (page == 4) {
        f.w = clamp(w - 28, 560, 960);
        f.h = clamp(h - 160, 320, 740);
        f.x = (w - f.w) / 2;
        f.y = (h - f.h - 56) / 2;
    }
    if (page == 0) {
        f.x -= 96;
        f.y -= 60;
    }
    if (page == 2) {
        f.x += 52;
        f.y += 50;
    }
    if (page >= 0 && S->position[page].placed) {
        f.x = S->position[page].x;
        f.y = S->position[page].y;
    }
    f.x = clamp(f.x, 0, w - f.w - 4);
    f.y = clamp(f.y, 34, h - 99 - f.h);
    return f;
}
static void restore(int x, int y, int w, int h) {
    if (w > 0 && h > 0)
        call(14, S->dark, pair(x, y), pair(w, h), 0);
}
// Skip the area covered by the new window, leaving room for rounded corners.
static void uncover(Frame old, Frame next) {
    int right = old.x + old.w + 4, bottom = old.y + old.h + 9;
    int left = clamp(next.x + 18, old.x, right);
    int end = clamp(next.x + next.w - 18, old.x, right);
    int top = clamp(next.y, old.y, bottom);
    int last = clamp(next.y + next.h, old.y, bottom);
    restore(old.x, old.y, old.w + 4, top - old.y);
    restore(old.x, last, old.w + 4, bottom - last);
    restore(old.x, top, left - old.x, last - top);
    restore(end, top, right - end, last - top);
}

__attribute__((noreturn, section(".text.entry"))) void _start(U event) {
    U size = call(4, 0, 0, 0, 0);
    int w = size >> 32, h = (unsigned)size;
    enum { PRESS = 1, DRAG, RELEASE };
    int action = event >> 62, click = action == PRESS;
    int wheel = (signed char)(event >> 48);
    int mx = (event >> 32) & 0xffff, my = (unsigned)event;
    int key = action || wheel ? 0 : event;
    int page = S->page;
    if (w < 600 || h < 480)
        goto exit;
    if (event == 256) {
        draw_clock(w, 0);
        goto yield;
    }
    Frame old = frame_for(page, w, h);
    int x = old.x, y = old.y;
    int moving = action == DRAG || action == RELEASE;
    int theme = click && my < 34 && mx >= w - 190 && mx < w - 86;
    int resize = 0, dismiss = 0, grab = 0;
    int scroll_layer = -1;
    if (wheel) {
        if (S->menu || S->dragging)
            goto yield;
        for (int i = S->count - 1; i >= 0; i--) {
            int id = S->order[i];
            Frame hit = frame_for(id, w, h);
            int sx = mx - hit.x, sy = my - hit.y;
            if (sx < 0 || sx >= hit.w || sy < 0 || sy >= hit.h)
                continue;
            if ((id == 4 && browser_scroll(hit, -wheel)) ||
                (id == 3 && scroll_terminal(-3 * wheel)) ||
                (id == 1 && scroll_files(wheel, sx, sy))) {
                scroll_layer = i;
                goto render;
            }
            goto yield;
        }
        goto yield;
    }
    int start_key = key == 512 + 0x5b || key == 512 + 0x5c;
    if (S->menu) {
        if (event == 257) {
            S->power = 3;
            start_menu(h);
            goto yield;
        }
        if (!click && key != 27 && !start_key)
            goto yield;
        int row = my - (h - 382);
        if (click && row >= 230 && row < 256 &&
            ((mx >= 32 && mx < 172) || (mx >= 188 && mx < 338))) {
            if (!S->power) {
                S->power = mx < 172 ? 1 : 2;
                start_menu(h);
                goto yield;
            }
            if (mx >= 188 && S->power != 3) {
                const char *cmd = S->power == 1 ? "restart" : "shutdown";
                call(11, (U)cmd, length(cmd), 0, 0);
                call(0, 2, 0, 0, 0);
            }
        }
        if (click && !S->power && mx >= 28 && mx < 346 && row >= 64 && row < 194 &&
            (mx - 28) % 164 < 154 && (row - 64) % 70 < 60)
            page = ((row - 64) / 70) * 2 + (mx - 28) / 164;
        if (click && !S->power && mx >= 192 && mx < 346 && row >= 20 && row < 46)
            page = 4;
        S->menu = S->power = 0;
        dismiss = 1;
        theme = 0;
        goto activate;
    }
    if (start_key || (click && mx >= 12 && mx < 128 && my >= h - 74 && my < h - 18)) {
        S->menu = 1;
        S->dragging = 0;
        start_menu(h);
        taskbar(w, h);
        goto yield;
    }
    if (page == 1 && F->mode && key) {
        files_input(key, 0, 0, 0);
        goto render;
    }
    if (key == 27)
        goto exit;
    if (click && !theme && my >= 34 && my < h - 90) {
        for (int i = S->count - 1; i >= 0; i--) {
            int id = S->order[i];
            Frame hit = frame_for(id, w, h);
            if (mx < hit.x || mx >= hit.x + hit.w || my < hit.y || my >= hit.y + hit.h)
                continue;
            if (id != page) {
                page = id;
                if (mx - hit.x >= 90 && my - hit.y < (id == 3 ? 33 : 46)) {
                    grab = 1;
                    S->grab_x = mx - hit.x;
                    S->grab_y = my - hit.y;
                }
                goto activate;
            }
            break;
        }
    }
    if (click)
        S->dragging = 0;
    if (moving) {
        if (!S->dragging || page < 0)
            goto yield;
        S->dragging = action == DRAG;
        S->position[page].placed = 1;
        S->position[page].x = clamp(mx - S->grab_x, 0, w - old.w - 4);
        S->position[page].y = clamp(my - S->grab_y, 34, h - 99 - old.h);
        if (S->position[page].x == x && S->position[page].y == y)
            goto yield;
    }
    int cx = mx - x, cy = my - y;
    int controls = page == 3 ? (cx >= 9 && cx < 76 && cy >= 6 && cy < 26)
                             : (cx >= 10 && cx < 90 && cy >= 10 && cy < 39);
    if (click && page >= 0 && !controls && cx >= 0 && cx < old.w && cy >= 0 &&
        cy < (page == 3 ? 33 : 46)) {
        S->dragging = 1;
        S->grab_x = cx;
        S->grab_y = cy;
        goto yield;
    }

    if (moving)
        goto render;
    if (event == 257 && page == 4)
        browser_receive();
    else if (event == 257)
        receive_output();
    else if (theme)
        S->dark = !S->dark;
    else if (click && my >= h - 86 && my < h - 14 && mx >= w / 2 - 144 && mx < w / 2 + 216) {
        int id = (mx - w / 2 + 144) / 72;
        page = id == page ? -1 : id;
    } else if (click && page == 3) {
        if (!controls)
            goto yield;
        if (cx < 55)
            page = -1;
        else {
            T->zoom = !T->zoom;
            T->scroll = 0;
            resize = 1;
        }
    } else if (click && controls) {
        page = -1;
    } else if (key == 9)
        page = (page + 1) % 5;
    else if (page == 4)
        browser_input(old, key, click, cx, cy);
    else if (page == 3 && !click) {
        int old_scroll = T->scroll;
        int action = edit(key);
        if (!action && old_scroll == T->scroll) {
            draw_terminal(old, INPUT_ROW);
            goto yield;
        }
        if (action == 2)
            call(0, 2, 0, 0, 0);
        if (action == 1)
            page = -1;
    } else if (page != 2 && key >= '1' && key <= '5')
        page = key - '1';
    else if (page == 2) {
        int previous = S->length, status = S->status;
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
        // Notes edits only append or remove the last character.
        if (status == 2 && S->status == 2 && previous != S->length) {
            int pos = previous < S->length ? previous : S->length;
            int ax = x + 34 + pos % 61 * 8, ay = y + 105 + pos / 61 * 18;
            box(ax, ay, 10, 16, 0xfff2cf, 0);
            if (pos % 61 == 60)
                box(x + 34, ay + 18, 2, 16, 0xfff2cf, 0);
            if (S->length > previous)
                call(6, (U)&S->note[pos], 1, pair(ax, ay), pair(1, INK));
            if (S->length < 476)
                box(x + 34 + S->length % 61 * 8, y + 105 + S->length / 61 * 18, 2, 16, ACCENT, 0);
            goto yield;
        }
    } else if (page == 1) {
        files_input(key, click, cx, cy);
    }
activate:
    if (page == 1 && S->page != 1 && !F->mode) {
        deselect();
        if (entry(0) < 0)
            F->dir[0] = 0;
    }
    if (page == 2 && S->page != 2 && S->status != 2 && S->status != -1) {
        S->length = readfile("note", S->note);
        S->status = 0;
    }
render:;
    int changed = page != S->page;
    int hiding = page < 0 && changed;
    if (changed || resize)
        S->dragging = grab;
    if (hiding) {
        S->count--;
        page = S->count ? S->order[S->count - 1] : -1;
    } else if (!event || changed) {
        raise_window(page);
    }
    Frame next = frame_for(page, w, h);
    if (!event || theme)
        call(14, S->dark, 0, 0, 0);
    else if (hiding)
        restore(old.x, old.y, old.w + 4, old.h + 9);
    else if (moving || resize)
        uncover(old, next);
    if (dismiss)
        restore(12, h - 382, 352, 284);
    // Repaint overlapping windows back to front only when exposed.
    int first = (hiding || moving || resize || theme || dismiss) ? 0 : S->count - 1;
    if (scroll_layer >= 0)
        first = scroll_layer;
    for (int i = first; i >= 0 && i < S->count; i++) {
        S->page = S->order[i];
        Frame f = frame_for(S->page, w, h);
        // A fully covered window cannot contribute pixels to this frame.
        if (i + 1 < S->count && f.x >= next.x + 18 && f.x + f.w + 4 <= next.x + next.w - 18 &&
            f.y >= next.y && f.y + f.h + 9 <= next.y + next.h)
            continue;
        if (S->page == 4)
            draw_browser(f);
        else if (S->page == 3) {
            int content_only = i == S->count - 1 && !changed && !theme && !dismiss &&
                               !moving && !resize && (scroll_layer < 0 || scroll_layer == i);
            draw_terminal(f, content_only ? CONTENT : FULL_WINDOW);
        } else
            window(f.x, f.y, w, h);
    }
    S->page = page;
    if (event && !changed && !theme && !dismiss)
        goto yield;
    box(0, 0, w, 34, 0x1c1b39, 0);
    label(18, 9, "Open Os", WHITE, 1);
    label(144, 9, app_name(page), 0xc9c2ff, 1);
    box(w - 190, 4, 104, 26, ACCENT, 8);
    centered(w - 138, 9, S->dark ? "Light mode" : "Dark mode", WHITE);
    draw_clock(w, 1);
    taskbar(w, h);
yield:
    call(0, 0, 0, 0, 0);
exit:
    call(0, 1, 0, 0, 0);
    __builtin_unreachable();
}
