#import <AppKit/AppKit.h>

static int total;

static void walk(id element, int depth) {
    total++;
    NSString *role = [element respondsToSelector:@selector(accessibilityRole)] ? [element accessibilityRole] : @"?";
    NSString *label = [element respondsToSelector:@selector(accessibilityTitle)] ? [element accessibilityTitle] : nil;
    if (label.length == 0 && [element respondsToSelector:@selector(accessibilityLabel)]) label = [element accessibilityLabel];
    id value = [element respondsToSelector:@selector(accessibilityValue)] ? [element accessibilityValue] : nil;
    fprintf(stderr, "ax: %*s%s \"%s\" %s\n", depth * 2, "", role.UTF8String ?: "-", label.UTF8String ?: "", value ? [[value description] UTF8String] : "");
    if (depth > 40) return;
    NSArray *children = [element respondsToSelector:@selector(accessibilityChildren)] ? [element accessibilityChildren] : nil;
    for (id child in children) walk(child, depth + 1);
}

static void probe(const char *when) {
    for (NSWindow *window in NSApp.windows) {
        if (window.title.length == 0) continue;
        total = 0;
        fprintf(stderr, "ax: ---- %s query of \"%s\"\n", when, window.title.UTF8String);
        walk(window.contentView, 0);
        fprintf(stderr, "ax: %d elements\n", total);
    }
}

__attribute__((constructor)) static void start(void) {
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 5 * NSEC_PER_SEC), dispatch_get_main_queue(), ^{ probe("first"); });
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 8 * NSEC_PER_SEC), dispatch_get_main_queue(), ^{
        probe("second");
        exit(0);
    });
}
