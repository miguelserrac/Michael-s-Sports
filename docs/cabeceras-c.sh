#!/bin/sh
# Cabeceras de C mínimas para la comprobación cruzada de Windows desde Linux (no se enlaza).
set -e
d=${1:?carpeta de destino}
mkdir -p "$d"
cd "$d"
printf '#pragma once\n#define assert(x) ((void)0)\n' > assert.h
printf '#pragma once\ntypedef unsigned long long size_t;\nvoid *malloc(size_t);\nvoid *calloc(size_t, size_t);\nvoid *realloc(void *, size_t);\nvoid free(void *);\nvoid abort(void);\nint abs(int);\nunsigned long _byteswap_ulong(unsigned long);\nunsigned long long _byteswap_uint64(unsigned long long);\nunsigned short _byteswap_ushort(unsigned short);\n' > stdlib.h
printf '#pragma once\ntypedef unsigned long long size_t;\nvoid *memcpy(void *, const void *, size_t);\nvoid *memmove(void *, const void *, size_t);\nvoid *memset(void *, int, size_t);\nint memcmp(const void *, const void *, size_t);\nsize_t strlen(const char *);\n' > string.h
printf '#pragma once\n#include <stddef.h>\ntypedef struct _iobuf FILE;\n' > stdio.h
