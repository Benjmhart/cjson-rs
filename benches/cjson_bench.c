#define _POSIX_C_SOURCE 200809L
#include "cJSON.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

static volatile size_t checksum;

static double now_seconds(void) {
    struct timespec time;
    clock_gettime(CLOCK_MONOTONIC, &time);
    return (double)time.tv_sec + (double)time.tv_nsec / 1000000000.0;
}

static unsigned char *read_input(const char *path, size_t *length) {
    FILE *file = fopen(path, "rb");
    unsigned char *input;
    if (file == NULL) return NULL;
    if (fseek(file, 0, SEEK_END) != 0) return NULL;
    *length = (size_t)ftell(file);
    if (fseek(file, 0, SEEK_SET) != 0) return NULL;
    input = (unsigned char *)malloc(*length + 1);
    if (input == NULL) return NULL;
    if (fread(input, 1, *length, file) != *length) return NULL;
    input[*length] = '\0';
    fclose(file);
    return input;
}

static void run_samples(const char *operation, const unsigned char *input, size_t length, size_t iterations, size_t samples, int formatted) {
    size_t sample;
    for (sample = 0; sample < samples; ++sample) {
        size_t iteration;
        double start = now_seconds();
        checksum = 0;
        if (formatted < 0) {
            for (iteration = 0; iteration < iterations; ++iteration) {
                cJSON *item = cJSON_ParseWithLength((const char *)input, length);
                if (item == NULL) abort();
                checksum += item->type;
                cJSON_Delete(item);
            }
        } else {
            cJSON *item = cJSON_ParseWithLength((const char *)input, length);
            if (item == NULL) abort();
            for (iteration = 0; iteration < iterations; ++iteration) {
                char *printed = formatted ? cJSON_Print(item) : cJSON_PrintUnformatted(item);
                if (printed == NULL) abort();
                checksum += strlen(printed);
                cJSON_free(printed);
            }
            cJSON_Delete(item);
        }
        printf("c,%s,%.9f,%zu,%zu\n", operation, now_seconds() - start, iterations, (size_t)checksum);
    }
}

int main(int argc, char **argv) {
    size_t length;
    size_t iterations;
    size_t samples;
    unsigned char *input;
    if (argc != 4) {
        fprintf(stderr, "usage: %s WORKLOAD ITERATIONS SAMPLES\n", argv[0]);
        return 2;
    }
    iterations = (size_t)strtoull(argv[2], NULL, 10);
    samples = (size_t)strtoull(argv[3], NULL, 10);
    input = read_input(argv[1], &length);
    if (input == NULL || iterations == 0 || samples == 0) return 3;
    run_samples("parse", input, length, iterations, samples, -1);
    run_samples("compact", input, length, iterations, samples, 0);
    run_samples("formatted", input, length, iterations, samples, 1);
    free(input);
    return 0;
}
