// The kernel dispatches shell commands only after the desktop has yielded.
#define T (&S->terminal)
static void copy_line(char *out, const char *in) {
    while ((*out++ = *in++)) {
    }
}
static void next_row(void) {
    if (T->count == ROWS)
        T->first = (T->first + 1) % ROWS;
    else
        T->count++;
    T->column = 0;
    T->rows[(T->first + T->count - 1) % ROWS][0] = 0;
}
static void append(const char *s, int n) {
    for (int i = 0; i < n; i++) {
        char c = s[i];
        if (c == '\f') {
            T->count = T->column = T->first = 0;
            continue;
        }
        if (!T->count)
            next_row();
        if (c == '\n') {
            next_row();
            continue;
        }
        if (T->column >= T->cols)
            next_row();
        char *row = T->rows[(T->first + T->count - 1) % ROWS];
        row[T->column++] = (c >= 32 && c < 127) ? c : ' ';
        row[T->column] = 0;
    }
}
static void update_prompt(void) {
    long n = call(13, 0, 0, (U)T->prompt, 32);
    T->prompt[n < 0 ? 0 : n] = 0;
}
static void receive_output(void) {
    char bytes[512];
    for (int offset = 0;;) {
        long n = call(12, offset, 0, (U)bytes, sizeof bytes);
        if (n <= 0)
            break;
        append(bytes, n);
        offset += n;
    }
    if (T->column)
        next_row();
    update_prompt();
}
// A trailing newline reserves an empty row for the next write. Never
// include that row in either the scroll range or the rendered page.
static int output_rows(void) {
    return T->count - (T->count && !T->column);
}
static int scroll_terminal(int rows) {
    int max = output_rows() > T->visible ? output_rows() - T->visible : 0;
    int old = T->scroll, offset = old + rows;
    T->scroll = offset < 0 ? 0 : offset > max ? max : offset;
    return old != T->scroll;
}
static int edit(int key) {
    int size = length(T->line), pos = T->cursor;
    if (key == 512 + 0x49 || key == 512 + 0x51) {
        scroll_terminal(key == 512 + 0x49 ? T->visible - 1 : 1 - T->visible);
        return 0;
    }
    T->scroll = 0;
    if (key == 13) {
        append(T->prompt, length(T->prompt));
        append(T->line, size);
        next_row();
        if (size) {
            copy_line(T->history[T->used % HISTORY], T->line);
            T->used++;
        }
        int close = size == 4 && T->line[0] == 'e' && T->line[1] == 'x' && T->line[2] == 'i' &&
                    T->line[3] == 't';
        if (!close)
            call(11, (U)T->line, size, 0, 0);
        T->line[0] = T->cursor = T->back = 0;
        return close ? 1 : 2;
    }
    if (key == 512 + 0x48 || key == 512 + 0x50) {
        if (!T->back)
            copy_line(T->draft, T->line);
        if (key == 512 + 0x48 && T->back < HISTORY && T->back < T->used)
            T->back++;
        if (key == 512 + 0x50 && T->back)
            T->back--;
        copy_line(T->line, T->back ? T->history[(T->used - T->back) % HISTORY] : T->draft);
        T->cursor = length(T->line);
    } else if (key == 512 + 0x4b && pos)
        T->cursor--;
    else if (key == 512 + 0x4d && pos < size)
        T->cursor++;
    else if (key == 512 + 0x47)
        T->cursor = 0;
    else if (key == 512 + 0x4f)
        T->cursor = size;
    else if ((key == 8 && pos) || (key == 512 + 0x53 && pos < size)) {
        if (key == 8)
            pos = --T->cursor;
        for (int i = pos; i < size; i++)
            T->line[i] = T->line[i + 1];
    } else if (key >= 32 && key < 127 && size < LIMIT) {
        for (int i = size; i >= pos; i--)
            T->line[i + 1] = T->line[i];
        T->line[T->cursor++] = key;
    }
    return 0;
}
#define BODY 0x222834
#define FG 0xe8e9ed
typedef struct { int x, y, w, h; } Frame;
static Frame terminal_frame(int w, int h) {
    int cols = w >= 1024 ? 120 : (w-64)/8;
    int rows = (h-194)/16;
    if (!T->zoom && rows > 30) rows = 30;
    int tw = cols*8+36, th = 48+rows*16;
    return (Frame){(w-tw)/2, (h-th)/2-30, tw, th};
}
static void terminal_layout(Frame f) {
    T->cols = clamp((f.w-36)/8, 20, 120);
    T->visible = clamp((f.h-48)/16-1, 1, ROWS-1);
    int max = output_rows() > T->visible ? output_rows()-T->visible : 0;
    T->scroll = clamp(T->scroll, 0, max);
}
static void traffic_light(int x, int y, Color color, Color shine) {
    box(x, y, 14, 14, color, 7);
    box(x + 3, y + 1, 8, 2, shine, 1);
}
enum { FULL_WINDOW, INPUT_ROW, CONTENT };
static void draw_terminal(Frame f, int update) {
    if (!T->prompt[0]) {
        update_prompt();
        const char *welcome = "Open Os shell   Type help for commands.   DuckDuckGo: web <query>\n";
        append(welcome, length(welcome));
    }
    int x = f.x, y = f.y, right = x + f.w;
    int end = output_rows() - T->scroll;
    int start = end > T->visible ? end - T->visible : 0;
    int input_y = y + 40 + (end - start) * 16;
    if (update == FULL_WINDOW) {
        shadow(x, y, f.w, f.h);
        box(x, y, f.w, f.h, 0x505156, 13);
        box(x + 1, y + 1, f.w - 2, f.h - 2, BODY, 12);
        box(x + 1, y + 1, f.w - 2, 31, 0x202020, 12);
        box(x + 1, y + 16, f.w - 2, 16, 0x202020, 0);
        box(x + 1, y + 32, f.w - 2, 1, 0x393c42, 0);
        traffic_light(x + 12, y + 9, 0xff5f57, 0xffaaa4);
        traffic_light(x + 35, y + 9, 0xffbd2e, 0xffe099);
        traffic_light(x + 58, y + 9, 0x28c840, 0x80ed91);
        box(x + 86, y + 10, 7, 4, 0x91dcff, 1);
        box(x + 86, y + 12, 15, 10, 0x58bce8, 2);
        box(x + 86, y + 12, 15, 2, 0xb3eaff, 1);
        mono(x + 109, y + 9, "Open Os  -  Shell  -", 0xbababa, 1);
        number(x + 277, y + 9, T->cols, 0xbababa, 1);
        mono(x + 301, y + 9, "x", 0xbababa, 1);
        number(x + 309, y + 9, T->visible + 1, 0xbababa, 1);
    } else if (update == CONTENT) {
        box(x + 10, y + 40, T->cols * 8, 16 * (T->visible + 1), BODY, 0);
    }
    if (update != INPUT_ROW) {
        int track = f.h - 48, total = output_rows();
        int thumb = total > T->visible ? track * T->visible / total : track;
        int offset = total > T->visible ? (track - thumb) * start / (total - T->visible) : 0;
        box(right - 16, y + 34, 14, f.h - 44, 0x1d1f23, 3);
        box(right - 14, y + 36 + offset, 10, thumb, 0x43464b, 5);
        for (int i = start; i < end; i++) {
            char *row = T->rows[(T->first+i)%ROWS];
            int n = length(row); if (n > T->cols) n = T->cols;
            call(6, (U)row, n, pair(x+10, y+40+(i-start)*16), pair(1, FG));
        }
    }
    box(x + 10, input_y, T->cols * 8, 16, BODY, 0);
    resize_grip(x, y, f.w, f.h);
    int prefix = length(T->prompt);
    mono(x + 10, input_y, T->prompt, FG, 1);
    int width = T->cols - prefix;
    int skip = T->cursor >= width ? T->cursor - width + 1 : 0;
    int n = length(T->line) - skip;
    call(6, (U)(T->line + skip), n > width ? width : n, pair(x + 10 + 8 * prefix, input_y),
         pair(1, FG));
    int caret = x + 10 + 8 * (prefix + T->cursor - skip);
    box(caret, input_y, 8, 16, 0xb4b6bc, 0);
    if (T->line[T->cursor])
        call(6, (U)(T->line + T->cursor), 1, pair(caret, input_y), pair(1, BODY));
}
