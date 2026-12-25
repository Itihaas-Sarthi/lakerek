#include <math.h>
#include <string.h>
#include <stdbool.h>
#include <ctype.h>
#include <stdio.h>
#include "fast.h"

/* int not_me(int x) { } */
struct point { int x; };
int helper(int x) { return x + STEP; }
double hypot2(double a, double b) { return sqrt(a * a + b * b); }
int add_up(const int *nums, int n) { int t = 0; for (int i = 0; i < n; i++) t += nums[i]; return t; }
void double_all(double *nums, size_t n) { for (size_t i = 0; i < n; i++) nums[i] *= 2; }
void sort_ints(int nums[], int n) {
  for (int i = 1; i < n; i++) for (int j = i; j > 0 && nums[j] < nums[j - 1]; j--) { int t = nums[j]; nums[j] = nums[j - 1]; nums[j - 1] = t; }
}
const char *shout(const char *text) { static char out[256]; int i = 0; for (; text[i] && i < 255; i++) out[i] = toupper((unsigned char)text[i]); out[i] = 0; return out; }
bool is_even_c(long n) { return n % 2 == 0; }
unsigned int wrap(unsigned int x) { return x + 1; }
void say_it(const char *who) { printf("C says hi to %s\n", who); }
int get_x(struct point p) { return p.x; }
int main(void) { return 0; }
