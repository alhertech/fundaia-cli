SECTIONS
{
  /DISCARD/ : { *(.eh_frame) *(.gcc_except_table*) }
}
INSERT AFTER .text;
