/* The guest program's layout, with its unwind tables where the loader and its unwinder look. */
ENTRY(guest_case)
PHDRS { text PT_LOAD FLAGS(5); data PT_LOAD FLAGS(6); eh PT_GNU_EH_FRAME FLAGS(4); }
SECTIONS {
  . = 0x150000000;
  .text : { *(.text*) } :text
  .rodata : { *(.rodata*) } :text
  .eh_frame_hdr : { *(.eh_frame_hdr) } :text :eh
  .eh_frame : { eh_frame_start = .; KEEP(*(.eh_frame)) eh_frame_end = .; } :text
  .gcc_except_table : { *(.gcc_except_table*) } :text
  . = ALIGN(0x10000);
  .data : { *(.data*) *(.got*) *(.bss*) *(COMMON) BYTE(0) . = ALIGN(0x1000); } :data
  /DISCARD/ : { *(.comment) *(.note*) }
}
