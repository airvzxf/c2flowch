#include <stdio.h>
#include <stdlib.h>

int first(int a) {
  do {
    return a;
  } while (a);
}

void check(int c) {
  if (c < 0)
    exit(1);
  if (c == 0) {
    puts("zero");
    abort();
  }
  printf("%d\n", c);
}

int main(int argc, char **argv) {
  check(argc);
  return first(argc);
}
