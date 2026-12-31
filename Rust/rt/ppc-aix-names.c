/* LLVM's AIX code generator calls the C library's memory routines by
 * their AIX names. Retro68's newlib has the plain names; forward. */
#include <string.h>
#include <strings.h>

void *___memmove(void *d, const void *s, size_t n) { return memmove(d, s, n); }
void *___memcpy(void *d, const void *s, size_t n) { return memcpy(d, s, n); }
void *___memset(void *d, int c, size_t n) { return memset(d, c, n); }
void ___bzero(void *d, size_t n) { memset(d, 0, n); }
