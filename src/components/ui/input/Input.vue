<script setup lang="ts">
import { ref, useAttrs, type HTMLAttributes } from 'vue';
import { useVModel } from '@vueuse/core';
import { cn } from '@/lib/utils';
import { X } from '@lucide/vue';

defineOptions({ inheritAttrs: false });
const attrs = useAttrs();
const input = ref<HTMLInputElement | null>(null);
defineExpose({ focus: () => input.value?.focus() });

const props = defineProps<{
  defaultValue?: string | number;
  modelValue?: string | number;
  class?: HTMLAttributes['class'];
}>();

const emits = defineEmits<{
  (e: 'update:modelValue', payload: string | number): void;
}>();

const modelValue = useVModel(props, 'modelValue', emits, {
  passive: true,
  defaultValue: props.defaultValue,
});
function canClear() {
  const type = String(attrs.type ?? 'text');
  return (
    ['text', 'search', 'email', 'url', 'tel', 'password', 'number'].includes(type) &&
    (attrs.disabled == null || attrs.disabled === false) &&
    (attrs.readonly == null || attrs.readonly === false) &&
    modelValue.value != null &&
    String(modelValue.value).length > 0
  );
}

function clear() {
  modelValue.value = '';
  input.value?.focus();
}
</script>

<template>
  <span class="relative block min-w-0 flex-1">
    <input
      ref="input"
      v-bind="attrs"
      v-model="modelValue"
      data-slot="input"
      :class="
        cn(
          'file:text-foreground placeholder:text-muted-foreground selection:bg-primary selection:text-primary-foreground dark:bg-input/30 border-input h-9 w-full min-w-0 rounded-md border bg-transparent px-3 py-1 text-base shadow-xs transition-[border-color,box-shadow] duration-150 outline-none file:inline-flex file:h-7 file:border-0 file:bg-transparent file:text-sm file:font-medium disabled:pointer-events-none disabled:cursor-not-allowed disabled:opacity-50 md:text-sm',
          'focus-visible:border-ring/60 focus-visible:ring-ring/15 focus-visible:ring-2',
          'aria-invalid:ring-destructive/20 dark:aria-invalid:ring-destructive/40 aria-invalid:border-destructive',
          props.class,
          canClear() && 'pr-9',
        )
      "
    />
    <button
      v-if="canClear()"
      type="button"
      aria-label="清除内容"
      class="absolute right-2 top-1/2 flex size-6 -translate-y-1/2 items-center justify-center rounded-sm text-muted-foreground hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
      @mousedown.prevent
      @click="clear"
    >
      <X class="size-4" />
    </button>
  </span>
</template>
