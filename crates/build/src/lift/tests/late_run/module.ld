/* Both modules' layout: the unwind tables are where `unwinder.c` and the loader look. */
PHDRS {
  text PT_LOAD FLAGS(5); data PT_LOAD FLAGS(6); dynamic PT_DYNAMIC FLAGS(6);
  tls PT_TLS FLAGS(4); eh PT_GNU_EH_FRAME FLAGS(4);
}
SECTIONS {
  . = 0;
  .text : { *(.text*) } :text
  .plt : { *(.plt) } :text
  .rodata : { *(.rodata*) } :text
  .eh_frame_hdr : { *(.eh_frame_hdr) } :text :eh
  .eh_frame : { eh_frame_start = .; KEEP(*(.eh_frame)) eh_frame_end = .; } :text
  .gcc_except_table : { *(.gcc_except_table*) } :text
  .dynsym : { *(.dynsym) } :text
  .hash : { *(.hash) } :text
  .dynstr : { *(.dynstr) } :text
  .rela.dyn : { *(.rela.dyn) } :text
  .rela.plt : { *(.rela.plt) } :text
  . = ALIGN(0x4000);
  .tdata : { *(.tdata*) } :data :tls
  .tbss : { *(.tbss*) } :data :tls
  .dynamic : { *(.dynamic) } :data :dynamic
  .got : { *(.got) } :data
  .got.plt : { *(.got.plt) } :data
  .data : { *(.data*) } :data
  .bss : { *(.bss*) *(COMMON) } :data
  /DISCARD/ : { *(.comment) *(.note*) }
}
