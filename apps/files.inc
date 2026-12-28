// Service 15 operates only inside the persistent volume.
enum { LIST, READ, NEW_FILE, NEW_FOLDER, MOVE, COPY, DELETE_ITEM, SAVE };
#define F (&S->files)
static long file_op(int op, int arg, const char *path) {
    copy_line(F->request.path, path);
    return call(15, op, arg, (U)&F->request, sizeof F->request);
}
static int join_path(char *out, const char *name) {
    int n = length(F->dir);
    if (!*name || n + !!n + length(name) > 255)
        return 0;
    copy_line(out, F->dir);
    if (n)
        out[n++] = '/';
    copy_line(out + n, name);
    return 1;
}
static int entry(int i) { return file_op(LIST, i, F->dir); }
static void deselect(void) {
    F->kind = F->first = F->mode = 0;
    F->selected[0] = 0;
}
static void select_entry(int i) {
    int kind = entry(i);
    if (kind <= 0)
        return;
    F->editor_back = F->preview_row = 0;
    F->kind = kind;
    copy_line(F->selected, F->request.data);
    if (kind == 1 && join_path(F->source, F->selected)) {
        long n = file_op(READ, 0, F->source);
        if (n < 0)
            F->kind = 3;
        else {
            for (int j = 0; j < n; j++)
                F->text[j] = F->request.data[j];
            F->text[n] = 0;
        }
    }
}
static void button(int x, int y, int w, const char *s, int active) {
    box(x, y, w, 26, active ? ACCENT : 0x3a484c, 6);
    centered(x + w / 2, y + 5, s, active ? WHITE : INK);
}
static const char *operation(int mode) {
    switch (mode) {
    case NEW_FILE:
        return "New file";
    case NEW_FOLDER:
        return "New folder";
    case MOVE:
        return F->pasting ? "Move here" : "Rename";
    case COPY:
        return "Copy here";
    case DELETE_ITEM:
        return "Delete permanently?";
    default:
        return "Edit text";
    }
}
static int scroll_files(int ticks, int x, int y, int w, int h) {
    int list_rows = (h-170)/25, preview_cols = (w-344)/8, preview_rows = (h-202)/18;
    if (F->mode == SAVE) {
        int old = F->editor_back;
        F->editor_back = clamp(old - ticks * 3, 0, F->editor_max);
        return old != F->editor_back;
    }
    if (F->mode)
        return 0;
    if (F->kind == 1 && x >= 318 && y >= 122 && y < h-42) {
        int rows = (length(F->text) + preview_cols-1) / preview_cols;
        int old = F->preview_row;
        F->preview_row = clamp(old + ticks * 2, 0, rows > preview_rows ? rows-preview_rows : 0);
        return old != F->preview_row;
    }
    int old = F->first;
    while (ticks > 0 && entry(F->first + list_rows) > 0) {
        F->first++;
        ticks--;
    }
    if (ticks < 0)
        F->first = clamp(F->first + ticks, 0, F->first);
    return old != F->first;
}
static void draw_files(int x, int y, int w, int h) {
    int list_rows = (h-170)/25, preview_cols = (w-344)/8, preview_rows = (h-202)/18;
    int editor_cols = (w-56)/8, editor_rows = (h-176)/16;
    if (F->mode) {
        label(x + 20, y + 60, operation(F->mode), ACCENT, 1);
        if (F->mode == SAVE) {
            mono(x + 148, y + 60, F->selected, INK, 1);
            box(x + 16, y + 84, w-32, h-156, 0x1c2629, 8);
            int row = 0, col = 0;
            for (int pass = 0; pass < 2; pass++) {
                if (pass) {
                    F->editor_max = row >= editor_rows ? row-editor_rows+1 : 0;
                    F->editor_back = clamp(F->editor_back, 0, F->editor_max);
                }
                int skip = F->editor_max - F->editor_back;
                row = col = 0;
                // Submit a visible line at a time, not one interrupt per letter.
                for (int i = 0; F->text[i];) {
                    int start = i;
                    while (F->text[i] && F->text[i] != '\n' && i - start < editor_cols)
                        i++;
                    col = i - start;
                    if (pass && col && row >= skip && row < skip + editor_rows)
                        call(6, (U)&F->text[start], col, pair(x + 24, y + 92 + 16 * (row - skip)),
                             pair(1, INK));
                    if (col == editor_cols || F->text[i] == '\n') {
                        if (col < editor_cols)
                            i++;
                        row++;
                        col = 0;
                    }
                }
                if (pass && !F->editor_back)
                    box(x + 24 + 8 * col, y + 92 + 16 * (row - skip), 2, 16, ACCENT, 0);
            }
        } else {
            label(x + 20, y + 100,
                  F->mode == DELETE_ITEM
                      ? F->selected
                      : "Name (1-32 letters, digits, dots, underscores or hyphens)",
                  INK, 1);
            if (F->mode != DELETE_ITEM) {
                box(x + 20, y + 128, w-40, 40, 0x1c2629, 6);
                mono(x + 30, y + 140, F->input, INK, 1);
                box(x + 30 + 8 * length(F->input), y + 140, 2, 16, ACCENT, 0);
            }
        }
        button(x + w - 220, y + h - 50, 92, "Cancel", 0);
        button(x + w - 120, y + h - 50, 100,
               F->mode == SAVE          ? "Save"
               : F->mode == DELETE_ITEM ? "Delete"
                                        : "OK",
               1);
        label(x + 16, y + h - 45,
              F->error          ? "Failed. Check name, space or contents."
              : F->mode == SAVE ? "Enter adds a line. Click Save."
                                : "Enter confirms. Esc cancels.",
              F->error ? 0xb22d41 : MUTED, 1);
        return;
    }
    button(x + 12, y + 54, 48, "Up", 0);
    int n = length(F->dir);
    label(x + 70, y + 59, n > 49 ? "..." : "/disk/", ACCENT, 1);
    mono(x + 118, y + 59, F->dir + (n > 49 ? n - 49 : 0), INK, 1);
    const char *tools[] = {"File +", "Folder +", "Open",  "Rename",
                           "Copy",   "Cut",      "Paste", "Delete"};
    for (int i = 0; i < 8; i++)
        button(x + 10 + i * 68, y + 88, 66, tools[i], i == 2 && F->kind);
    box(x + 10, y + 122, 302, h-164, 0x1c2629, 8);
    box(x + 318, y + 122, w-328, h-164, 0x303d41, 8);
    int count = 0;
    for (; count < list_rows; count++) {
        int kind = entry(F->first + count);
        if (kind <= 0)
            break;
        int yy = y + 124 + 25 * count;
        const char *name = F->request.data;
        int same = 0;
        while (name[same] && name[same] == F->selected[same])
            same++;
        if (!name[same] && !F->selected[same])
            box(x + 12, yy, 298, 24, 0x3b5550, 5);
        box(x + 20, yy + 6, 14, 12, kind == 2 ? 0xe6a33c : 0x5999ec, 2);
        if (kind == 2)
            box(x + 20, yy + 4, 7, 4, 0xe6a33c, 1);
        mono(x + 42, yy + 4, name, INK, 1);
    }
    if (!count)
        label(x + 26, y + 146, "No items", MUTED, 1);
    if (F->kind == 1) {
        char preview[477];
        int total = length(F->text);
        int max_row = (total+preview_cols-1)/preview_cols-preview_rows;
        F->preview_row = clamp(F->preview_row, 0, max_row > 0 ? max_row : 0);
        const char *start = F->text + preview_cols * F->preview_row;
        int i = 0;
        for (; i < 476 && i < preview_cols*preview_rows && start[i]; i++)
            preview[i] = start[i] == '\n' ? ' ' : start[i];
        preview[i] = 0;
        lines(x + 326, y + 136, preview, preview_cols, preview_rows);
        number(x + 326, y + h - 70, length(F->text), ACCENT, 1);
        label(x + 360, y + h - 70, "bytes", MUTED, 1);
    } else
        label(x + 330, y + 140,
              F->kind == 2   ? "Folder  /  Open to browse"
              : F->kind == 3 ? "Preview unavailable"
                             : "Select an item",
              MUTED, 1);
    button(x + 12, y + h - 38, 66, "< Prev", 0);
    button(x + 86, y + h - 38, 66, "Next >", 0);
    label(x + 168, y + h - 33,
          F->error  ? "Unavailable. Check selection or disk."
          : F->clip ? "Clipboard ready. Choose Paste."
                    : "Select an item, then Open or Enter.",
          MUTED, 1);
}
static void files_input(int key, int click, int x, int y, int w, int h) {
    int list_rows = (h-170)/25;
    int mode = F->mode;
    F->error = 0;
    if (mode) {
        if (key == 27 || (click && y >= h-50 && y < h-24 && x >= w-220 && x < w-128)) {
            F->mode = 0;
            if (mode == SAVE)
                deselect();
            return;
        }
        if ((key == 13 && mode != SAVE) || (click && y >= h-50 && y < h-24 && x >= w-120 && x < w-20)) {
            char path[256];
            F->error = 1;
            if (mode == SAVE) {
                int n = length(F->text);
                for (int i = 0; i < n; i++)
                    F->request.data[i] = F->text[i];
                if (file_op(SAVE, n, F->source) < 0)
                    return;
            } else if (mode == DELETE_ITEM) {
                if (file_op(mode, 0, F->source) < 0)
                    return;
            } else {
                if (!join_path(path, F->input))
                    return;
                if (mode == MOVE || mode == COPY) {
                    copy_line(F->request.data, path);
                    if (file_op(mode, 0, F->pasting ? F->clipboard : F->source) < 0)
                        return;
                    if (F->pasting)
                        F->clip = 0;
                } else if (file_op(mode, 0, path) < 0)
                    return;
            }
            deselect();
            F->error = 0;
            return;
        }
        if (mode == DELETE_ITEM)
            return;
        if (key)
            F->editor_back = 0;
        char *buf = mode == SAVE ? F->text : F->input;
        int n = length(buf);
        if (key == 8 && n)
            buf[n - 1] = 0;
        else if ((key >= 32 && key < 127) || key == 13) {
            if (n >= (mode == SAVE ? 476 : 32)) {
                F->error = 1;
                return;
            }
            buf[n] = key == 13 ? '\n' : key;
            buf[n + 1] = 0;
        }
        return;
    }
    if (key == 8 || (click && x >= 12 && x < 60 && y >= 54 && y < 80)) {
        int n = length(F->dir);
        while (n && F->dir[n - 1] != '/')
            n--;
        F->dir[n ? n - 1 : 0] = 0;
        deselect();
        return;
    }
    if (click && x >= 10 && x < 312 && y >= 124 && y < 124+list_rows*25) {
        select_entry(F->first + (y - 124) / 25);
        return;
    }
    if (click && y >= h-38 && y < h-12 && x >= 12 && x < 152) {
        if (x < 80 && F->first)
            F->first = clamp(F->first - list_rows, 0, F->first);
        if (x >= 86 && entry(F->first + list_rows) > 0)
            F->first += list_rows;
        F->kind = 0;
        F->selected[0] = 0;
        return;
    }
    int tool = key == 13                                           ? 2
               : key == 512 + 0x53                                 ? 7
               : click && x >= 10 && x < 554 && y >= 88 && y < 114 ? (x - 10) / 68
                                                                   : -1;
    if (tool < 0)
        return;
    F->input[0] = 0;
    F->pasting = 0;
    if (tool < 2)
        F->mode = tool ? NEW_FOLDER : NEW_FILE;
    else if (tool == 6 && F->clip) {
        F->mode = F->clip;
        F->pasting = 1;
        copy_line(F->input, F->clip_name);
    } else if (!F->kind || !join_path(F->source, F->selected))
        F->error = 1;
    else if (tool == 2 && F->kind == 2) {
        copy_line(F->dir, F->source);
        deselect();
    } else if (tool == 2 && F->kind == 1)
        F->mode = SAVE;
    else if (tool == 3)
        F->mode = MOVE;
    else if ((tool == 4 && F->kind != 2) || tool == 5) {
        copy_line(F->clipboard, F->source);
        copy_line(F->clip_name, F->selected);
        F->clip = tool == 4 ? COPY : MOVE;
    } else if (tool == 7)
        F->mode = DELETE_ITEM;
    else
        F->error = 1;
}
