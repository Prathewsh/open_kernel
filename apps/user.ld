ENTRY(_start)
PHDRS { text PT_LOAD FLAGS(5); }
SECTIONS {
    . = 0x200000000000;
    .text : { *(.text.entry) *(.text*) *(.rodata*) } :text
}
