<script setup lang="ts">
import { computed, reactive, ref, watch } from 'vue';
import { open as openFileDialog } from '@tauri-apps/plugin-dialog';
import { resourceImage } from '@/lib/library-preferences';
import { api } from '@/lib/api';
import { useWorkspaceStore } from '@/stores/workspace';
import type { LaunchSetItemInput } from '@/lib/types';
import {
  AppWindow,
  FileText,
  Globe,
  GripVertical,
  Layers,
  Plus,
  ArrowDown,
  ArrowUp,
  Link2,
  Search,
  Star,
  Trash2,
  X,
} from '@lucide/vue';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import { Badge } from '@/components/ui/badge';
import { Input } from '@/components/ui/input';
import { Switch } from '@/components/ui/switch';
import { Checkbox } from '@/components/ui/checkbox';
import { Field, FieldGroup, FieldLabel } from '@/components/ui/field';
import { ScrollArea } from '@/components/ui/scroll-area';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog';

const props = defineProps<{ open: boolean; editingId: string }>();
const emit = defineEmits<{ 'update:open': [value: boolean]; saved: [id: string] }>();

const store = useWorkspaceStore();
const form = reactive({
  name: '',
  description: '',
  autostart: false,
  is_favorite: false,
});
type EditorMember = {
  key: string;
  resource_id: string | null;
  name_snapshot: string;
  enabled: boolean;
};
const members = ref<EditorMember[]>([]);
const icon = ref<string | null>(null);
const initialIcon = ref<string | null>(null);
const formSaving = ref(false);
const memberQuery = ref('');
const pickerSelected = ref<string[]>([]);
const relinkingKey = ref<string | null>(null);
const dragKey = ref('');

let memberKey = 0;
function nextKey() {
  memberKey += 1;
  return `member-${memberKey}`;
}

const resourcesById = computed(() => new Map(store.resources.map((item) => [item.id, item])));
const relinkingMember = computed(() =>
  relinkingKey.value ? members.value.find((item) => item.key === relinkingKey.value) : null,
);
const enabledValidCount = computed(
  () =>
    members.value.filter(
      (member) =>
        member.enabled && member.resource_id && resourcesById.value.has(member.resource_id),
    ).length,
);
const pickerResults = computed(() => {
  const used = new Set(
    members.value.flatMap((member) => (member.resource_id ? [member.resource_id] : [])),
  );
  const keyword = memberQuery.value.trim().toLocaleLowerCase();
  return store.resources.filter(
    (item) =>
      !used.has(item.id) &&
      (!keyword || `${item.name} ${item.target}`.toLocaleLowerCase().includes(keyword)),
  );
});
const kindLabel = (kind: string | null) =>
  kind === 'app' ? '应用' : kind === 'web' ? '网页' : kind === 'file' ? '文件' : '';
function kindIcon(kind: string | null) {
  return kind === 'web' ? Globe : kind === 'file' ? FileText : AppWindow;
}
function memberIcon(member: EditorMember) {
  const resource = member.resource_id ? resourcesById.value.get(member.resource_id) : undefined;
  return resource ? resourceImage(store.settings.client, resource) : null;
}

watch(
  () => props.open,
  (open) => {
    if (!open) return;
    pickerSelected.value = [];
    memberQuery.value = '';
    relinkingKey.value = null;
    dragKey.value = '';
    formSaving.value = false;
    const set = props.editingId
      ? store.launchSets.find((item) => item.id === props.editingId)
      : undefined;
    if (props.editingId && !set) {
      store.notify('找不到要编辑的应用组，可能已被删除。');
      emit('update:open', false);
      return;
    }
    if (set) {
      form.name = set.name;
      form.description = set.description;
      form.autostart = set.autostart;
      form.is_favorite = set.is_favorite;
      members.value = [...set.items]
        .sort((a, b) => a.sort_order - b.sort_order)
        .map((item) => ({
          key: nextKey(),
          resource_id: item.resource_id,
          name_snapshot: item.name_snapshot,
          enabled: item.enabled,
        }));
      icon.value = set.icon_data;
      initialIcon.value = set.icon_data;
    } else {
      form.name = '';
      form.description = '';
      form.autostart = false;
      form.is_favorite = false;
      members.value = [];
      icon.value = null;
      initialIcon.value = null;
    }
  },
);

function close() {
  if (formSaving.value) return;
  emit('update:open', false);
}
function addMember(resourceId: string) {
  const resource = resourcesById.value.get(resourceId);
  if (!resource) return;
  members.value.push({
    key: nextKey(),
    resource_id: resourceId,
    name_snapshot: resource.name,
    enabled: true,
  });
}
function addSelected() {
  for (const id of pickerSelected.value) addMember(id);
  pickerSelected.value = [];
  memberQuery.value = '';
}
function relinkTo(resourceId: string) {
  const member = relinkingMember.value;
  const resource = resourcesById.value.get(resourceId);
  if (!member || !resource) return;
  member.resource_id = resourceId;
  member.name_snapshot = resource.name;
  relinkingKey.value = null;
}
function removeMember(key: string) {
  members.value = members.value.filter((member) => member.key !== key);
  if (relinkingKey.value === key) relinkingKey.value = null;
}
function moveMember(key: string, direction: number) {
  const index = members.value.findIndex((member) => member.key === key);
  const target = index + direction;
  if (index < 0 || target < 0 || target >= members.value.length) return;
  const next = [...members.value];
  [next[index], next[target]] = [next[target]!, next[index]!];
  members.value = next;
}
function dropMember(key: string) {
  if (!dragKey.value || dragKey.value === key) return;
  const from = members.value.findIndex((member) => member.key === dragKey.value);
  const to = members.value.findIndex((member) => member.key === key);
  if (from < 0 || to < 0) return;
  const next = [...members.value];
  const [moved] = next.splice(from, 1);
  next.splice(to, 0, moved!);
  members.value = next;
  dragKey.value = '';
}
function togglePicker(id: string, selected: boolean) {
  pickerSelected.value = selected
    ? [...new Set([...pickerSelected.value, id])]
    : pickerSelected.value.filter((value) => value !== id);
}
async function chooseIcon() {
  const path = await openFileDialog({ filters: [{ name: 'PNG 图标', extensions: ['png'] }] });
  if (typeof path !== 'string') return;
  try {
    icon.value = await api.readIcon(path);
  } catch (error) {
    store.notify(String(error));
  }
}

async function save() {
  if (formSaving.value) return;
  if (!form.name.trim()) {
    store.notify('请填写应用组名称');
    return;
  }
  if (form.autostart && enabledValidCount.value === 0) {
    store.notify('应用组没有已启用的有效成员：请先关闭开机自启动，或启用至少一个有效成员');
    return;
  }
  formSaving.value = true;
  try {
    const items: LaunchSetItemInput[] = members.value.map((member) => ({
      resource_id: member.resource_id,
      name_snapshot: member.name_snapshot,
      enabled: member.enabled,
    }));
    const payload = {
      name: form.name.trim(),
      description: form.description.trim(),
      is_favorite: form.is_favorite,
      autostart: form.autostart,
      items,
    };
    // 图标三态：未改动则省略（保留），改为 null 表示清除，字符串表示替换。
    const iconChanged = icon.value !== initialIcon.value;
    const value = iconChanged ? { ...payload, icon_data: icon.value } : payload;
    const saved = props.editingId
      ? await api.updateLaunchSet(props.editingId, value)
      : await api.createLaunchSet(value);
    await store.reloadLaunchSets();
    store.notify(props.editingId ? '应用组已保存' : '应用组已创建');
    emit('saved', saved.id);
    emit('update:open', false);
  } catch (error) {
    store.notify(`保存失败：${String(error)}`);
  } finally {
    formSaving.value = false;
  }
}
</script>

<template>
  <Dialog
    :open="open"
    @update:open="
      (value) => {
        if (!value && !formSaving) emit('update:open', false);
      }
    "
  >
    <DialogContent class="flex max-h-[85dvh] flex-col sm:max-w-2xl">
      <DialogHeader>
        <DialogTitle>{{ editingId ? '编辑应用组' : '新建应用组' }}</DialogTitle>
        <DialogDescription>
          应用组把多个启动项组合成一次启动：点击组即可按顺序打开全部已启用的成员。
        </DialogDescription>
      </DialogHeader>
      <form class="flex min-h-0 flex-col gap-5" @submit.prevent="save">
        <fieldset :disabled="formSaving" class="min-h-0 overflow-y-auto p-1">
          <FieldGroup>
            <Field>
              <FieldLabel for="launch-set-name">名称</FieldLabel>
              <Input
                id="launch-set-name"
                v-model="form.name"
                maxlength="80"
                placeholder="例如：开始工作"
              />
            </Field>
            <Field>
              <FieldLabel for="launch-set-description">备注（可选）</FieldLabel>
              <Input
                id="launch-set-description"
                v-model="form.description"
                maxlength="500"
                placeholder="说明这个组用于什么场景"
              />
            </Field>
            <Field>
              <FieldLabel>自定义图标</FieldLabel>
              <div class="flex items-center gap-2">
                <span
                  class="flex size-10 items-center justify-center rounded-xl bg-primary/10 text-primary"
                >
                  <img v-if="icon" :src="icon" alt="" class="size-10 object-contain" />
                  <Layers v-else class="size-6" />
                </span>
                <Button type="button" variant="outline" @click="chooseIcon">选择 PNG</Button>
                <Button type="button" variant="ghost" :disabled="icon === null" @click="icon = null"
                  >恢复默认</Button
                >
              </div>
            </Field>
            <Field>
              <FieldLabel>成员（{{ members.length }}）</FieldLabel>
              <Card class="flex flex-col gap-3 p-4">
                <div class="relative">
                  <Search
                    class="pointer-events-none absolute left-3 top-1/2 size-4 -translate-y-1/2 text-muted-foreground"
                  />
                  <Input
                    v-model="memberQuery"
                    class="pl-9"
                    placeholder="搜索应用库中的启动项（支持名称与路径）"
                    aria-label="搜索要添加的启动项"
                  />
                </div>
                <p v-if="relinkingMember" class="flex items-center gap-2 text-xs text-primary">
                  <Link2 class="size-4" />
                  正在为失效成员「{{
                    relinkingMember.name_snapshot
                  }}」重新关联：点击下方一项完成关联。
                  <Button
                    type="button"
                    variant="ghost"
                    size="icon-xs"
                    aria-label="取消重新关联"
                    @click="relinkingKey = null"
                    ><X
                  /></Button>
                </p>
                <ScrollArea class="max-h-44">
                  <div class="flex flex-col">
                    <div
                      v-for="item in pickerResults"
                      :key="item.id"
                      class="flex min-w-0 items-center gap-3 rounded-xl px-2 py-2 hover:bg-accent"
                    >
                      <Checkbox
                        v-if="!relinkingKey"
                        :model-value="pickerSelected.includes(item.id)"
                        :aria-label="`选择 ${item.name}`"
                        @update:model-value="(value) => togglePicker(item.id, value === true)"
                      />
                      <span class="flex size-8 shrink-0 items-center justify-center">
                        <img
                          v-if="resourceImage(store.settings.client, item)"
                          :src="resourceImage(store.settings.client, item)!"
                          alt=""
                          class="size-8 object-contain"
                        /><component :is="kindIcon(item.kind)" v-else class="size-6 text-primary" />
                      </span>
                      <button
                        type="button"
                        class="min-w-0 flex-1 text-left"
                        @click="relinkingKey ? relinkTo(item.id) : undefined"
                      >
                        <span class="block truncate text-sm">{{ item.name }}</span>
                        <span class="block truncate text-xs text-muted-foreground">{{
                          item.target
                        }}</span>
                      </button>
                      <Badge v-if="kindLabel(item.kind)" variant="secondary">{{
                        kindLabel(item.kind)
                      }}</Badge>
                    </div>
                    <p
                      v-if="!pickerResults.length"
                      class="px-2 py-4 text-center text-sm text-muted-foreground"
                    >
                      {{
                        store.resources.length
                          ? '没有匹配的启动项，请调整关键词。'
                          : '应用库中还没有启动项，请先添加。'
                      }}
                    </p>
                  </div>
                </ScrollArea>
                <Button
                  v-if="!relinkingKey"
                  type="button"
                  variant="outline"
                  size="sm"
                  class="self-start"
                  :disabled="!pickerSelected.length"
                  @click="addSelected"
                  ><Plus data-icon="inline-start" />添加所选（{{ pickerSelected.length }}）</Button
                >
              </Card>
              <div v-if="members.length" class="mt-2 flex flex-col gap-1">
                <div
                  v-for="(member, index) in members"
                  :key="member.key"
                  class="flex min-w-0 items-center gap-2 rounded-xl px-2 py-2 hover:bg-accent/60"
                  :class="dragKey === member.key ? 'opacity-40' : ''"
                  :draggable="true"
                  @dragstart="dragKey = member.key"
                  @dragover.prevent
                  @drop.prevent="dropMember(member.key)"
                  @dragend="dragKey = ''"
                >
                  <GripVertical
                    class="size-4 shrink-0 cursor-grab text-muted-foreground"
                    aria-hidden="true"
                  />
                  <span class="flex size-8 shrink-0 items-center justify-center">
                    <img
                      v-if="memberIcon(member)"
                      :src="memberIcon(member)!"
                      alt=""
                      class="size-8 object-contain"
                    /><component
                      :is="kindIcon(member.resource_id ? 'app' : null)"
                      v-else
                      class="size-6 text-primary"
                    />
                  </span>
                  <span class="min-w-0 flex-1">
                    <span class="flex items-center gap-2">
                      <span class="truncate text-sm">{{ member.name_snapshot }}</span>
                      <Badge v-if="!member.resource_id" variant="destructive">已失效</Badge>
                      <Badge
                        v-else-if="kindLabel(resourcesById.get(member.resource_id)?.kind ?? null)"
                        variant="secondary"
                        >{{ kindLabel(resourcesById.get(member.resource_id)?.kind ?? null) }}</Badge
                      >
                    </span>
                    <span v-if="!member.resource_id" class="block text-xs text-muted-foreground"
                      >原启动项已被移除，可重新关联或删除该成员</span
                    >
                  </span>
                  <Button
                    type="button"
                    variant="ghost"
                    size="icon-xs"
                    :disabled="!member.resource_id"
                    :aria-label="`重新关联 ${member.name_snapshot}`"
                    title="重新关联"
                    @click="relinkingKey = member.key"
                    ><Link2
                  /></Button>
                  <Button
                    type="button"
                    variant="ghost"
                    size="icon-xs"
                    :disabled="index === 0"
                    aria-label="上移"
                    @click="moveMember(member.key, -1)"
                    ><ArrowUp
                  /></Button>
                  <Button
                    type="button"
                    variant="ghost"
                    size="icon-xs"
                    :disabled="index === members.length - 1"
                    aria-label="下移"
                    @click="moveMember(member.key, 1)"
                    ><ArrowDown
                  /></Button>
                  <Switch
                    :model-value="member.enabled"
                    :aria-label="`${member.enabled ? '停用' : '启用'} ${member.name_snapshot}`"
                    @update:model-value="(value) => (member.enabled = value === true)"
                  />
                  <Button
                    type="button"
                    variant="ghost"
                    size="icon-xs"
                    :aria-label="`移除 ${member.name_snapshot}`"
                    title="移除成员"
                    @click="removeMember(member.key)"
                    ><Trash2
                  /></Button>
                </div>
              </div>
              <p v-else class="text-xs text-muted-foreground">
                还没有成员。允许保存空组，但空组不能启动，也不能开启开机自启动。
              </p>
            </Field>
            <Field orientation="horizontal">
              <FieldLabel for="launch-set-autostart">开机自启动</FieldLabel>
              <Switch
                id="launch-set-autostart"
                :model-value="form.autostart"
                @update:model-value="(value) => (form.autostart = value === true)"
              />
            </Field>
            <p class="text-xs text-muted-foreground">
              开启后，Windows 登录时自动启动此组中已启用的有效成员；不需要同时开启 Lumo
              自身的开机自启动。当前可启动成员：{{ enabledValidCount }} 个。
            </p>
            <Field orientation="horizontal">
              <FieldLabel for="launch-set-favorite"> <Star class="size-4" />收藏应用组 </FieldLabel>
              <Switch
                id="launch-set-favorite"
                :model-value="form.is_favorite"
                @update:model-value="(value) => (form.is_favorite = value === true)"
              />
            </Field>
          </FieldGroup>
        </fieldset>
        <DialogFooter class="shrink-0">
          <Button type="button" variant="outline" :disabled="formSaving" @click="close"
            >取消</Button
          >
          <Button type="submit" :disabled="formSaving">{{
            formSaving ? '保存中…' : editingId ? '保存应用组' : '创建应用组'
          }}</Button>
        </DialogFooter>
      </form>
    </DialogContent>
  </Dialog>
</template>
