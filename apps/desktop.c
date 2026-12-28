// The shell calls _start for each event. Keep state at the low end of the
// private user stack so that the scheduler can run between interactions.
typedef unsigned long U;
typedef unsigned int Color;
#include "terminal.h"
typedef struct {
    int page, length, status, clock_minute;
    int menu, power, order[5], count;
    char search[32];
    int category, menu_selected, menu_focus, search_cursor;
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
    int context, context_x, context_y, display_w, display_h, zoom;
    int previous_w, previous_h, previous_zoom;
    struct {
        int x, y, placed, w, h, sized;
    } position[5];
    int dragging, grab_x, grab_y;
    int resizing, resize_edges, resize_x, resize_y, resize_w, resize_h;
} State;
_Static_assert(sizeof(State) < 28672, "reserve 4 KiB of call stack");
#define S ((State *)0x200000009000UL)
#define INK 0xd6dedc
#define WHITE 0xffffff
#define MUTED 0x9eafad
#define ACCENT 0x28ad95
#define PAPER 0x252f32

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
static void shadow(int x, int y, int w, int h) { call(17, pair(x,y), pair(w,h), 0, 0); }
static void scissor(int x, int y, int w, int h) { call(18, pair(x,y), pair(w,h), 0, 0); }
static void resize_grip(int x, int y, int w, int h) {
    for (int i = 0; i < 3; i++)
        box(x+w-8-i*3, y+h-5, 2, 2, 0x637371, 0);
}
#include "terminal.inc"
#include "files.inc"
static void draw_clock(int w, int force);
#include "taskbar.inc"
#include "browser.inc"
#include "display.inc"
static void window(Frame f, int w, int h) {
    int x = f.x, y = f.y;
    shadow(x, y, f.w, f.h);
    box(x, y, f.w, f.h, PAPER, 10);
    box(x, y, f.w, 46, 0x1d2528, 10);
    box(x, y + 24, f.w, 22, 0x1d2528, 0);
    box(x + 17, y + 16, 14, 14, 0xfb696d, 7);
    label(x + 43, y + 15, "Close", MUTED, 1);
    centered(x + f.w / 2, y + 15, app_name(S->page), INK);
    if (S->page == 0) {
        icon(x + 28, y + 74, 0);
        label(x + 90, y + 68, "Open Os", INK, 2);
        label(x + 91, y + 104, "open_kernel 0.1.0   /   x86_64   /   UEFI", MUTED, 1);
        box(x + 28, y + 144, f.w - 56, 108, 0x303d41, 12);
        label(x + 46, y + 160, "Desktop", MUTED, 1);
        label(x + 244, y + 160, "User mode  /  Ring 3", ACCENT, 1);
        label(x + 46, y + 190, "Display", MUTED, 1);
        number(x + 244, y + 190, w, INK, 1);
        label(x + 288, y + 190, "x", INK, 1);
        number(x + 308, y + 190, h, INK, 1);
        label(x + 46, y + 220, "Heap used (KiB)", MUTED, 1);
        number(x + 244, y + 220, call(9, 0, 0, 0, 0) / 1024, INK, 1);
        label(x + 30, y + f.h - 44, "1 System     2 Files     3 Notes     4 Terminal     5 Browser", MUTED, 1);
    } else if (S->page == 1) {
        draw_files(x, y, f.w, f.h);
    } else {
        label(x + 24, y + 62, "/disk/note", INK, 1);
        box(x + f.w - 154, y + 54, 130, 32, ACCENT, 8);
        label(x + f.w - 138, y + 62, "Save (Enter)", WHITE, 1);
        box(x + 20, y + 94, f.w - 40, f.h - 149, 0x34413f, 9);
        lines(x + 34, y + 105, S->note, (f.w - 72) / 8, (f.h - 176) / 18);
        if (S->length < 476)
            box(x + 34 + (S->length % ((f.w - 72) / 8)) * 8, y + 105 + S->length / ((f.w - 72) / 8) * 18, 2, 16, ACCENT, 0);
        label(x + 24, y + f.h - 38,
              S->status == 1    ? "Saved to disk"
              : S->status == -1 ? "Save failed"
              : S->status == 2  ? "Unsaved changes"
                                : "Type a note. Tab switches apps.",
              MUTED, 1);
    }
    resize_grip(x, y, f.w, f.h);
}
static void draw_clock(int w, int force) {
    int t = call(8, 0, 0, 0, 0);
    if (!force && S->clock_minute == t)
        return;
    S->clock_minute = t;
    int h = (unsigned)call(4, 0, 0, 0, 0);
    box(w - 64, h - 29, 40, 16, 0x1c2427, 0);
    char clock[6] = {'0' + t / 600, '0' + t / 60 % 10, ':', '0' + t % 60 / 10, '0' + t % 10, 0};
    mono(w - 64, h - 29, clock, WHITE, 1);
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
    if (page >= 0 && S->position[page].sized) {
        f.w = S->position[page].w; f.h = S->position[page].h;
    }
    f.w = clamp(f.w, page == 3 ? 420 : 560, w - 4);
    f.h = clamp(f.h, page == 3 ? 240 : 320, h - 53);
    if (page == 3) terminal_layout(f);
    f.x = clamp(f.x, 0, w - f.w - 4);
    f.y = clamp(f.y, 0, h - 53 - f.h);
    return f;
}
static void restore(int x, int y, int w, int h) {
    if (w > 0 && h > 0)
        call(14, S->dark, pair(x, y), pair(w, h), 0);
    desktop_marks();
}
__attribute__((noreturn, section(".text.entry"))) void _start(U event) {
    U size = call(4, 0, 0, 0, 0);
    int w = size >> 32, h = (unsigned)size;
    enum { PRESS = 1, DRAG, RELEASE };
    int action = event >> 62, click = action == PRESS;
    int right_click = click && (event & (1UL << 61));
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
    if (!S->zoom) {
        U native = call(16, 0, 0, 0, 0);
        S->display_w = native >> 32; S->display_h = (unsigned)native;
        S->zoom = recommended_zoom(native);
        if (S->zoom != 100) call(16, 1, native, S->zoom, 0);
        w = call(4, 0, 0, 0, 0) >> 32; h = (unsigned)call(4, 0, 0, 0, 0);
    }
    Frame old = frame_for(page, w, h);
    int x = old.x, y = old.y;
    int moving = action == DRAG || action == RELEASE;
    int theme = click && my >= h - 42 && mx >= w - 190 && mx < w - 86;
    int resize = 0, dismiss = 0, grab = 0;
    int scroll_layer = -1;
    if (S->context) {
        if (right_click) {
            S->context = 1;
            S->context_x = clamp(mx, 0, w - 244);
            S->context_y = clamp(my, 0, h - 208);
            dismiss = 1; event = 0; goto render;
        }
        if (key == 27) {
            S->context = S->context == 2 ? 1 : 0;
            dismiss = 1; event = 0; goto render;
        }
        if (!click) goto yield;
        int dx = mx - S->context_x, dy = my - S->context_y;
        if (dx < 0 || dx >= (S->context == 1 ? 240 : 336) || dy < 0 ||
            dy >= (S->context == 1 ? 156 : 424)) {
            S->context = 0; dismiss = 1; event = 0; goto render;
        }
        U native = call(16, 0, 0, 0, 0);
        int rw = S->display_w, rh = S->display_h, zoom = S->zoom;
        if (S->context == 1) {
            if (dy >= 8 && dy < 38) S->context = 0; // Refresh.
            else if (dy >= 42 && dy < 72) { S->context = 0; page = 3; }
            else if (dy >= 76 && dy < 106) S->context = 2;
            else if (dy >= 110 && dy < 140) {
                rw = native >> 32; rh = (unsigned)native; zoom = recommended_zoom(native);
                if (!apply_display(rw, rh, zoom)) goto yield;
                S->context = 0;
            } else goto yield;
        } else {
            if (dy >= 366 && dy < 392) {
                if (dx >= 12 && dx < 100) S->context = 1;
                else if (dx >= 110 && dx < 210 && S->previous_zoom) {
                    if (!apply_display(S->previous_w, S->previous_h, S->previous_zoom)) goto yield;
                } else if (dx >= 220 && dx < 324) {
                    if (!apply_display(native >> 32, (unsigned)native, recommended_zoom(native))) goto yield;
                } else goto yield;
            } else if (dy >= 88 && dy < 88 + resolution_count(native) * 30) {
                U mode = resolution_at(native, (dy - 88) / 30);
                rw = mode >> 32; rh = (unsigned)mode;
                // The recommended native option also restores crisp 100% scaling.
                if ((dy - 88) / 30 == 0) zoom = recommended_zoom(native);
                if (!apply_display(rw, rh, zoom)) goto yield;
            } else if (dy >= 236 && dy < 356) {
                zoom = zoom_at((dy - 236) / 30);
                if (!apply_display(rw, rh, zoom)) goto yield;
            } else goto yield;
        }
        w = call(4, 0, 0, 0, 0) >> 32;
        h = (unsigned)call(4, 0, 0, 0, 0);
        S->dragging = 0;
        dismiss = 1; event = 0; goto render;
    }
    if (right_click) {
        if (S->menu || my >= h - 44) goto yield;
        for (int i = S->count - 1; i >= 0; i--) {
            Frame hit = frame_for(S->order[i], w, h);
            if (mx >= hit.x && mx < hit.x + hit.w && my >= hit.y && my < hit.y + hit.h)
                goto yield;
        }
        if (!S->zoom) {
            U native = call(16, 0, 0, 0, 0);
            S->display_w = native >> 32; S->display_h = (unsigned)native; S->zoom = recommended_zoom(native);
        }
        S->context = 1;
        S->context_x = clamp(mx, 0, w - 244);
        S->context_y = clamp(my, 0, h - 208);
        S->dragging = 0;
        display_menu(w, h); goto yield;
    }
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
                (id == 1 && scroll_files(wheel, sx, sy, hit.w, hit.h))) {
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
            if (S->power) S->power = 3;
            else if (page == 4) browser_receive();
            else receive_output();
            start_menu(h); goto yield;
        }
        int top = menu_top(h), row = my - top;
        int n = length(S->search);
        if (!S->power && !click) {
            if (key >= 32 && key < 127 && n < 31) {
                for (int i = n; i >= S->search_cursor; i--) S->search[i+1] = S->search[i];
                S->search[S->search_cursor++] = key;
                S->menu_selected = S->menu_focus = 0;
            } else if (key == 8 && S->search_cursor) {
                for (int i = --S->search_cursor; i < n; i++) S->search[i] = S->search[i+1];
                S->menu_selected = 0;
            } else if (key == 512 + 0x53 && S->search_cursor < n) {
                for (int i = S->search_cursor; i < n; i++) S->search[i] = S->search[i+1];
                S->menu_selected = 0;
            } else if (key == 512 + 0x4b) {
                if (S->search_cursor) S->search_cursor--;
            } else if (key == 512 + 0x4d) {
                if (S->search_cursor < n) S->search_cursor++;
            } else if (key == 512 + 0x47) S->search_cursor = 0;
            else if (key == 512 + 0x4f) S->search_cursor = n;
            else if (key == 9) S->menu_focus = !S->menu_focus;
            else if (key == 512 + 0x48 || key == 512 + 0x50) {
                int step = key == 512 + 0x48 ? -1 : 1;
                if (S->menu_focus) {
                    S->category = (S->category + step + 6) % 6;
                    S->menu_selected = 0;
                } else {
                    int count = 0;
                    while (menu_app(count) >= 0) count++;
                    if (count) S->menu_selected = (S->menu_selected + step + count) % count;
                }
            } else if (key == 13) {
                if (S->menu_focus) { S->menu_focus = 0; start_menu(h); goto yield; }
                int id = menu_app(S->menu_selected);
                if (id < 0) goto yield;
                page = id; goto close_menu;
            } else if (key == 27 || start_key) goto close_menu;
            start_menu(h); goto yield;
        }
        if (S->power && key == 27) {
            S->power = 0; start_menu(h); goto yield;
        }
        if (!click && key != 27 && !start_key) goto yield;
        if (click && row >= menu_footer(h) && row < menu_footer(h) + 26 &&
            ((mx >= 16 && mx < 208) || (mx >= 220 && mx < 424))) {
            if (!S->power) {
                S->power = mx < 220 ? 1 : 2;
                start_menu(h); goto yield;
            }
            if (mx < 208) { S->power = 0; start_menu(h); goto yield; }
            if (S->power != 3) {
                const char *cmd = S->power == 1 ? "restart" : "shutdown";
                call(11, (U)cmd, length(cmd), 0, 0);
                call(0, 2, 0, 0, 0);
            }
        }
        if (!S->power && click && mx >= 270 && mx < 430 && row >= 94 && row < 299 && (row - 94) % 35 < 30) {
            S->category = (row - 94) / 35;
            S->menu_selected = 0; S->menu_focus = 1;
            start_menu(h); goto yield;
        }
        if (!S->power && click && mx >= 8 && mx < 260 && row >= 100 && row < 400 && (row - 100) % 60 < 54) {
            int id = menu_app((row - 100) / 60);
            if (id >= 0) { page = id; goto close_menu; }
        }
        // Search, empty results, dividers and menu padding keep the launcher open.
        if (click && mx < 440 && row >= 0 && row < menu_height(h)) {
            if (row >= 56 && row < 84) S->menu_focus = 0;
            start_menu(h); goto yield;
        }
close_menu:
        S->menu = S->power = 0;
        dismiss = 1;
        theme = 0;
        goto activate;
    }
    if (start_key || (click && mx >= 0 && mx < 128 && my >= h - 44)) {
        S->menu = 1;
        S->search[0] = 0; S->category = 0;
        S->menu_selected = S->menu_focus = S->search_cursor = 0;
        S->dragging = 0;
        start_menu(h);
        taskbar(w, h);
        goto yield;
    }
    if (page == 1 && F->mode && key) {
        files_input(key, 0, 0, 0, old.w, old.h);
        goto render;
    }
    if (key == 27)
        goto exit;
    if (click && mx < 108 && my < 200 && S->count == 0) {
        page = my < 100 ? 1 : 0; goto activate;
    }
    if (click && !theme && my >= 0 && my < h - 44) {
        S->resizing = 0;
        for (int i = S->count - 1; i >= 0; i--) {
            int id = S->order[i]; Frame hit = frame_for(id, w, h);
            if (mx < hit.x || mx >= hit.x+hit.w || my < hit.y || my >= hit.y+hit.h) continue;
            int edge = (mx < hit.x+7 ? 1 : mx >= hit.x+hit.w-7 ? 2 : 0) |
                       (my < hit.y+6 ? 4 : my >= hit.y+hit.h-7 ? 8 : 0);
            if (edge) {
                S->resizing = 1; S->resize_edges = edge;
                S->resize_x = hit.x; S->resize_y = hit.y;
                S->resize_w = hit.w; S->resize_h = hit.h;
                S->grab_x = mx; S->grab_y = my; S->dragging = 0;
                page = id; goto activate;
            }
            if (id != page) {
                page = id;
                if (mx-hit.x >= 90 && my-hit.y < (id == 3 ? 33 : 46)) {
                    grab = 1; S->grab_x = mx-hit.x; S->grab_y = my-hit.y;
                }
                goto activate;
            }
            break;
        }
    }
    if (moving && S->resizing && page >= 0) {
        int left = S->resize_x, top = S->resize_y;
        int right = left+S->resize_w, bottom = top+S->resize_h;
        int minw = page == 3 ? 420 : 560, minh = page == 3 ? 240 : 320;
        if (S->resize_edges & 1) left = clamp(S->resize_x + mx-S->grab_x, 0, right-minw);
        if (S->resize_edges & 2) right = clamp(S->resize_x+S->resize_w + mx-S->grab_x, left+minw, w-4);
        if (S->resize_edges & 4) top = clamp(S->resize_y + my-S->grab_y, 0, bottom-minh);
        if (S->resize_edges & 8) bottom = clamp(S->resize_y+S->resize_h + my-S->grab_y, top+minh, h-53);
        S->position[page].x = left; S->position[page].y = top;
        S->position[page].w = right-left; S->position[page].h = bottom-top;
        S->position[page].placed = S->position[page].sized = 1;
        S->resizing = action == DRAG;
        resize = 1; goto render;
    }
    if (click)
        S->dragging = 0;
    if (moving) {
        if (!S->dragging || page < 0)
            goto yield;
        S->dragging = action == DRAG;
        S->position[page].placed = 1;
        S->position[page].x = clamp(mx - S->grab_x, 0, w - old.w - 4);
        S->position[page].y = clamp(my - S->grab_y, 0, h - 53 - old.h);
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
    else if (click && my >= h - 44 && mx >= 136 && mx < 456) {
        int id = (mx - 136) / 64;
        page = id == page ? -1 : id;
    } else if (click && page == 3) {
        if (!controls)
            goto yield;
        if (cx < 55)
            page = -1;
        else {
            S->position[3].sized = 0;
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
        int cols = (old.w - 72) / 8;
        if (key == 13 || (click && mx >= x + old.w - 154 && mx < x + old.w - 24 && my >= y + 54 && my < y + 86)) {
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
            int ax = x + 34 + pos % cols * 8, ay = y + 105 + pos / cols * 18;
            box(ax, ay, 10, 16, 0x34413f, 0);
            if (pos % cols == cols - 1)
                box(x + 34, ay + 18, 2, 16, 0x34413f, 0);
            if (S->length > previous)
                call(6, (U)&S->note[pos], 1, pair(ax, ay), pair(1, INK));
            if (S->length < 476)
                box(x + 34 + S->length % cols * 8, y + 105 + S->length / cols * 18, 2, 16, ACCENT, 0);
            goto yield;
        }
    } else if (page == 1) {
        files_input(key, click, cx, cy, old.w, old.h);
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
    } else if (page >= 0 && (!event || changed || dismiss)) {
        raise_window(page);
    }
    Frame next = frame_for(page, w, h);
    int dl = old.x < next.x ? old.x : next.x;
    int dt = old.y < next.y ? old.y : next.y;
    int dr = old.x+old.w > next.x+next.w ? old.x+old.w : next.x+next.w;
    int db = old.y+old.h > next.y+next.h ? old.y+old.h : next.y+next.h;
    if (scroll_layer >= 0) {
        Frame dirty = frame_for(S->order[scroll_layer], w, h);
        dl = dirty.x; dt = dirty.y; dr = dirty.x+dirty.w; db = dirty.y+dirty.h;
    }
    dl = clamp(dl-8, 0, w); dt = clamp(dt-8, 0, h);
    dr = clamp(dr+8, dl, w); db = clamp(db+8, dt, h);
    if (!event || theme || dismiss) { dl = dt = 0; dr = w; db = h; }
    scissor(dl, dt, dr-dl, db-dt);
    restore(dl, dt, dr-dl, db-dt);
    for (int i = 0; i < S->count; i++) {
        S->page = S->order[i]; Frame f = frame_for(S->page, w, h);
        if (f.x+f.w+8 <= dl || f.x-8 >= dr || f.y+f.h+8 <= dt || f.y-8 >= db) continue;
        if (S->page == 4) draw_browser(f);
        else if (S->page == 3) draw_terminal(f, FULL_WINDOW);
        else window(f, w, h);
    }
    call(18, 0, 0, 0, 0);
    S->page = page;
    taskbar(w, h);
    draw_clock(w, 1);
    if (S->context) display_menu(w, h);
yield:
    call(0, 0, 0, 0, 0);
exit:
    call(0, 1, 0, 0, 0);
    __builtin_unreachable();
}
