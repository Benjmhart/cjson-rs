/* C reference process for safe, subprocess-based differential tests. */
#define _POSIX_C_SOURCE 200809L
#include "cJSON.h"

#include <errno.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static int hex_digit(char input) {
    if (input >= '0' && input <= '9') return input - '0';
    if (input >= 'a' && input <= 'f') return input - 'a' + 10;
    if (input >= 'A' && input <= 'F') return input - 'A' + 10;
    return -1;
}

static unsigned char *decode_hex(char *text, size_t *length) {
    size_t digits = strlen(text);
    size_t i;
    unsigned char *bytes;
    if (strcmp(text, "-") == 0) digits = 0;
    if (digits % 2 != 0) return NULL;
    *length = digits / 2;
    bytes = (unsigned char *)malloc(*length + 1);
    if (bytes == NULL) return NULL;
    for (i = 0; i < *length; ++i) {
        int high = hex_digit(text[i * 2]);
        int low = hex_digit(text[i * 2 + 1]);
        if (high < 0 || low < 0) {
            free(bytes);
            return NULL;
        }
        bytes[i] = (unsigned char)((high << 4) | low);
    }
    bytes[*length] = '\0';
    return bytes;
}

static void print_hex(const unsigned char *bytes) {
    static const char digits[] = "0123456789abcdef";
    size_t i;
    size_t length = strlen((const char *)bytes);
    if (length == 0) {
        putchar('-');
        return;
    }
    for (i = 0; i < length; ++i) {
        putchar(digits[bytes[i] >> 4]);
        putchar(digits[bytes[i] & 15]);
    }
}

static void parse_case(unsigned char *input, size_t length, int length_mode, int strict) {
    const char *end = NULL;
    cJSON *item;
    char *compact;
    char *formatted;
    if (length_mode) {
        item = cJSON_ParseWithLengthOpts((const char *)input, length, &end, strict);
    } else {
        item = cJSON_ParseWithOpts((const char *)input, &end, strict);
    }
    if (item == NULL) {
        const char *error = cJSON_GetErrorPtr();
        printf("E %td\n", error == NULL ? -1 : error - (const char *)input);
        return;
    }
    compact = cJSON_PrintUnformatted(item);
    formatted = cJSON_Print(item);
    if (compact == NULL || formatted == NULL) {
        printf("E -1\n");
    } else {
        printf("O %td ", end - (const char *)input);
        print_hex((unsigned char *)compact);
        putchar(' ');
        print_hex((unsigned char *)formatted);
        putchar('\n');
    }
    cJSON_free(compact);
    cJSON_free(formatted);
    cJSON_Delete(item);
}

static void number_case(const char *text) {
    uint64_t bits;
    double number;
    cJSON *item;
    char *printed;
    errno = 0;
    bits = (uint64_t)strtoull(text, NULL, 16);
    if (errno != 0) {
        printf("E -1\n");
        return;
    }
    memcpy(&number, &bits, sizeof(number));
    item = cJSON_CreateNumber(number);
    printed = cJSON_PrintUnformatted(item);
    printf("O ");
    print_hex((unsigned char *)printed);
    putchar('\n');
    cJSON_free(printed);
    cJSON_Delete(item);
}

int main(int argc, char **argv) {
    char *line = NULL;
    size_t capacity = 0;
    ssize_t read;
    enum { PARSE, LENGTH, STRICT, MINIFY, NUMBER } mode;
    if (argc != 2) return 2;
    setvbuf(stdout, NULL, _IOLBF, 0);
    if (strcmp(argv[1], "parse") == 0) mode = PARSE;
    else if (strcmp(argv[1], "length") == 0) mode = LENGTH;
    else if (strcmp(argv[1], "strict") == 0) mode = STRICT;
    else if (strcmp(argv[1], "minify") == 0) mode = MINIFY;
    else if (strcmp(argv[1], "number") == 0) mode = NUMBER;
    else return 2;

    while ((read = getline(&line, &capacity, stdin)) >= 0) {
        size_t length = 0;
        unsigned char *input;
        while (read > 0 && (line[read - 1] == '\n' || line[read - 1] == '\r')) line[--read] = '\0';
        if (mode == NUMBER) {
            number_case(line);
            continue;
        }
        input = decode_hex(line, &length);
        if (input == NULL) {
            free(line);
            return 3;
        }
        if (mode == MINIFY) {
            cJSON_Minify((char *)input);
            printf("M ");
            print_hex(input);
            putchar('\n');
        } else {
            parse_case(input, length, mode == LENGTH, mode == STRICT);
        }
        free(input);
    }
    free(line);
    return ferror(stdin) ? 4 : 0;
}
