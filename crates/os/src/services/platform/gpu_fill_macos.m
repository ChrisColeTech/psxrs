// The GPU filler (docs/waves/ISSREF.md item 0): one small compute dispatch at a time on a Metal
// queue of its own, the next committed when the last completes, while filling is on. macOS's GPU
// performance controller clocks an Apple GPU down when it is in use but not full, and holds it
// there; the filler fills the gaps so the GPU reads full and keeps its clock. When to fill is
// decided by the caller (gpu's `platform/gpu_keepalive.rs`), from the GPU's state residency.
#import <Foundation/Foundation.h>
#import <Metal/Metal.h>
#include <stdatomic.h>
#include <stdbool.h>
#include <stdint.h>

static atomic_bool fill_filling;
static atomic_bool fill_in_flight;

static id<MTLCommandQueue> fill_queue;
static id<MTLComputePipelineState> fill_pipeline;
static id<MTLBuffer> fill_out, fill_steps;

static void fill_submit(void) {
    @autoreleasepool {
        id<MTLCommandBuffer> buffer = [fill_queue commandBufferWithUnretainedReferences];
        id<MTLComputeCommandEncoder> encoder = [buffer computeCommandEncoder];
        if (!buffer || !encoder) {
            atomic_store(&fill_in_flight, false);
            return;
        }
        buffer.label = @"psxrs gpu fill";
        [encoder setComputePipelineState:fill_pipeline];
        [encoder setBuffer:fill_out offset:0 atIndex:0];
        [encoder setBuffer:fill_steps offset:0 atIndex:1];
        [encoder dispatchThreads:MTLSizeMake(64, 1, 1) threadsPerThreadgroup:MTLSizeMake(64, 1, 1)];
        [encoder endEncoding];
        [buffer addCompletedHandler:^(id<MTLCommandBuffer> done) {
            (void)done;
            if (atomic_load(&fill_filling)) {
                fill_submit();
            } else {
                atomic_store(&fill_in_flight, false);
            }
        }];
        [buffer commit];
    }
}

// Starts or stops filling.
void psxrs_gpu_fill_set(bool fill) {
    atomic_store(&fill_filling, fill);
    if (fill && !atomic_exchange(&fill_in_flight, true)) fill_submit();
}

// Makes the filler's queue and kernel, `steps` loop steps a thread (about 0.4 ms of GPU time a
// dispatch at 20000 when nothing else runs). False when the device or kernel can't be made.
bool psxrs_gpu_fill_create(uint32_t steps) {
    if (!steps) return false;
    @autoreleasepool {
        id<MTLDevice> device = MTLCreateSystemDefaultDevice();
        if (!device) return false;
        NSString *source = @"#include <metal_stdlib>\n"
                            "using namespace metal;\n"
                            "kernel void fill(device uint* out [[buffer(0)]], constant uint& steps [[buffer(1)]],\n"
                            "                 uint id [[thread_position_in_grid]]) {\n"
                            "    uint x = id + 1;\n"
                            "    for (uint i = 0; i < steps; ++i) { x = x * 1664525u + 1013904223u; }\n"
                            "    out[id] = x;\n"
                            "}\n";
        NSError *error = nil;
        id<MTLLibrary> library = [device newLibraryWithSource:source options:nil error:&error];
        id<MTLFunction> function = [library newFunctionWithName:@"fill"];
        if (!function) return false;
        fill_pipeline = [device newComputePipelineStateWithFunction:function error:&error];
        fill_queue = [device newCommandQueue];
        fill_out = [device newBufferWithLength:64 * 4 options:MTLResourceStorageModePrivate];
        fill_steps = [device newBufferWithBytes:&steps length:4 options:MTLResourceStorageModeShared];
        if (!fill_pipeline || !fill_queue || !fill_out || !fill_steps) return false;
        fill_queue.label = @"psxrs gpu fill";
        return true;
    }
}
