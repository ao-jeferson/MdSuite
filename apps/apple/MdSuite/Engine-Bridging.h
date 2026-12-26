#include <stddef.h>
#include <stdint.h>

// Defined in crates/mdsuite-ffi.
char *mdsuite_parse(const uint8_t *input, size_t len);
void mdsuite_free(char *json);
