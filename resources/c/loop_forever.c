#include <stdio.h>

int main() {
  int i = 0;
  for (;; i++) {
    if (i % 2)
      continue;
    if (i > 6)
      break;
    printf("%d\n", i);
  }
  do {
    i--;
    if (i < 0)
      break;
  } while (1);
  while (true) {
    puts("forever");
  }
}
