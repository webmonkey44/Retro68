/* LLVM's AIX code generator calls some C library routines by their AIX
 * names (the AIX entries in llvm/include/llvm/IR/RuntimeLibcalls.td).
 * Retro68's newlib has the plain names; forward. */
#include <string.h>
#include <strings.h>

void *___memmove(void *d, const void *s, size_t n) { return memmove(d, s, n); }
void *___memcpy(void *d, const void *s, size_t n) { return memcpy(d, s, n); }
void *___memset(void *d, int c, size_t n) { return memset(d, c, n); }
void ___bzero(void *d, size_t n) { memset(d, 0, n); }
int ___memcmp(const void *a, const void *b, size_t n) { return memcmp(a, b, n); }
void *___memccpy(void *d, const void *s, int c, size_t n) { return memccpy(d, s, c, n); }
size_t ___strlen(const char *s) { return strlen(s); }
int ___strcmp(const char *a, const char *b) { return strcmp(a, b); }
char *___strcpy(char *d, const char *s) { return strcpy(d, s); }
char *___strstr(const char *h, const char *n) { return strstr(h, n); }
