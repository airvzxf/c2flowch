#include <stdio.h>

void skip(int n) {
  while (n--) continue;
}

void odd(int n) {
  while (n--) {
    if (n % 2 == 0) continue;
    printf("%d\n", n);
  }
}

int main(int argc, char **argv) {
  (void)argv;
  skip(argc);
  odd(argc);
  return 0;
}
