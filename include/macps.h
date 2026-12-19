// macps 核心的 C 接口，实现在 src/ffi.rs。两边的结构体布局必须保持一致。
//
// 内存约定：返回的快照、查询结果和目录列表都由引擎持有，
// 在下一次同类调用、refresh 或 free 之前有效。引擎不是线程安全的。
#ifndef MACPS_H
#define MACPS_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

typedef struct MacpsEngine MacpsEngine;

typedef struct {
    uint32_t pid;
    int64_t ppid;            // 没有父进程时为 -1
    int64_t uid;             // 读不到时为 -1
    float cpu;
    uint64_t memory;         // 字节
    uint64_t start_time;     // Unix 时间戳（秒）
    uint64_t run_time;       // 秒
    uint8_t kind;            // 0 = 命令行，1 = App，2 = 系统
    const char *name;
    const char *command;     // 读不到时为空字符串
    const char *executable;  // 可能为 NULL
    const char *cwd;         // 可能为 NULL
    const char *tty;         // 可能为 NULL（后台进程）
    const char *user;
    const char *status;
} MacpsProcess;

typedef struct {
    const MacpsProcess *items;
    size_t len;
    uint64_t total_memory;
    uint32_t my_uid;
} MacpsSnapshot;

typedef struct {
    uint8_t view;            // 0 = 命令行，1 = 后台命令行，2 = 全部
    bool only_mine;
    const char *filter;      // 可以为 NULL
    const char *cwd;         // 只看这个工作目录，可以为 NULL
    uint8_t sort;            // 0 = CPU，1 = 内存，2 = PID，3 = 名称，4 = 目录，5 = 运行时长
    bool reverse;
    bool tree;
} MacpsQuery;

typedef struct {
    uint32_t index;          // 快照中的下标
    uint32_t depth;          // 树形模式下的层级
} MacpsRow;

typedef struct {
    const MacpsRow *items;
    size_t len;
    size_t counts[3];        // 同样的“仅我的/搜索”条件下（不含 cwd），三个视图各自的进程数
} MacpsRows;

typedef struct {
    const char *path;
    uint32_t count;
} MacpsDirectory;

typedef struct {
    const MacpsDirectory *items;
    size_t len;
} MacpsDirectories;

MacpsEngine *macps_engine_new(void);
MacpsEngine *macps_engine_new_demo(const char *scenario);
void macps_engine_free(MacpsEngine *engine);
MacpsSnapshot macps_engine_refresh(MacpsEngine *engine);
MacpsRows macps_engine_query(MacpsEngine *engine, const MacpsQuery *query);
MacpsDirectories macps_engine_directories(MacpsEngine *engine, bool only_mine);
int32_t macps_kill(uint32_t pid, bool force);

#endif
