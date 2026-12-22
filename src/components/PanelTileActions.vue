<script setup lang="ts">
import { computed } from 'vue';
import { Ellipsis } from '@lucide/vue';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { Button } from '@/components/ui/button';
import { useWorkspaceStore } from '@/stores/workspace';
import {
  contentActions,
  launchSetActions,
  resourceActions,
  type PanelAction,
  type PanelActionId,
} from '@/lib/panel-actions';
import { fixedLaunchSetIds } from '@/lib/launcher-preferences';

export interface PanelActionTarget {
  id: string;
  title: string;
  kind: string;
  resourceId?: string;
}

const props = defineProps<{ item: PanelActionTarget }>();
defineEmits<{ run: [action: PanelActionId, item: PanelActionTarget] }>();

const store = useWorkspaceStore();
const actions = computed<PanelAction[]>(() => {
  const item = props.item;
  if (
    item.kind === 'resource' ||
    item.kind === 'recent' ||
    item.kind === 'pinned' ||
    item.kind === 'group'
  ) {
    const resourceId = item.kind === 'resource' ? item.id : item.resourceId;
    const resource = resourceId
      ? store.resources.find((candidate) => candidate.id === resourceId)
      : undefined;
    return resource ? resourceActions(resource, resource.is_favorite) : [];
  }
  if (item.kind === 'note' || item.kind === 'sticky' || item.kind === 'countdown') {
    return contentActions(item.kind, item.title);
  }
  if (item.kind === 'launch_set') {
    const pinned = fixedLaunchSetIds(store.settings.client).includes(item.id);
    return launchSetActions({ id: item.id, name: item.title }, pinned);
  }
  return [];
});
</script>

<template>
  <DropdownMenu v-if="actions.length > 1">
    <DropdownMenuTrigger as-child
      ><Button
        variant="ghost"
        size="icon-xs"
        class="absolute right-0.5 top-0.5 z-10 bg-background/70 opacity-0 transition-opacity focus-visible:opacity-100 group-hover/tile:opacity-100 group-focus-within/tile:opacity-100"
        :aria-label="`更多操作：${item.title}`"
        :title="`更多操作：${item.title}`"
        @click.stop
        ><Ellipsis
      /></Button>
    </DropdownMenuTrigger>
    <DropdownMenuContent align="end" class="w-44" @click.stop>
      <DropdownMenuItem
        v-for="action in actions"
        :key="action.id"
        @click.stop="$emit('run', action.id, item)"
        >{{ action.label }}</DropdownMenuItem
      >
    </DropdownMenuContent>
  </DropdownMenu>
</template>
