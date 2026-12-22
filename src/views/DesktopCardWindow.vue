<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue';
import type { ComponentPublicInstance } from 'vue';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { LogicalSize, PhysicalPosition } from '@tauri-apps/api/dpi';
import { ask, open } from '@tauri-apps/plugin-dialog';
import {
  AppWindow,
  Check,
  ChevronDown,
  ChevronUp,
  Ellipsis,
  FileText,
  Globe,
  LayoutGrid,
  Lock,
  LockOpen,
  Pencil,
  Pin,
  PinOff,
  RefreshCw,
  Save,
  Search,
  Trash2,
  X,
} from '@lucide/vue';
import { api } from '@/lib/api';
import { desktopCardIcon } from '@/lib/desktop-card-icons';
import { applySettings, watchSystemTheme } from '@/lib/theme';
import { useToastMessage } from '@/lib/toast-message';
import type { AppSettings, DesktopCardIconSize } from '@/lib/types';
import type { DesktopCard, DesktopCardItem } from '@/lib/types';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import ConfirmDialog from '@/components/ui/ConfirmDialog.vue';
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSub,
  ContextMenuSubTrigger,
  ContextMenuSubContent,
  ContextMenuTrigger,
} from '@/components/ui/context-menu';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';

const cardId = new URLSearchParams(location.search).get('desktop-card') ?? '';
const card = ref<DesktopCard | null>(null);
const destinations = ref<Pick<DesktopCard, 'id' | 'title'>[]>([]);
const dropHint = ref(false);
const snapGuide = ref<{ x: string | null; y: string | null }>({ x: null, y: null });
const error = useToastMessage();
const removers: (() => void)[] = [];
let disposed = false;
let settings: AppSettings | undefined;
let geometryTimer: ReturnType<typeof setTimeout> | undefined;
const lastGeometry = { x: 0, y: 0, width: 0, height: 0 };

const searchOpen = ref(false);
// 批量管理：选择条目并移动到其他卡片；期间禁用拖动排序，避免误操作。
const batchMode = ref(false);
const selectedItems = ref<string[]>([]);
const moving = ref(false);
const selectedSet = computed(() => new Set(selectedItems.value));
const allSelected = computed(
  () =>
    filteredItems.value.length > 0 &&
    filteredItems.value.every((item) => selectedSet.value.has(item.id)),
);
function toggleBatchMode() {
  batchMode.value = !batchMode.value;
  selectedItems.value = [];
}
function toggleSelect(id: string) {
  selectedItems.value = selectedItems.value.includes(id)
    ? selectedItems.value.filter((value) => value !== id)
    : [...selectedItems.value, id];
}
function toggleSelectAll() {
  const ids = filteredItems.value.map((item) => item.id);
  selectedItems.value = allSelected.value
    ? selectedItems.value.filter((id) => !ids.includes(id))
    : [...new Set([...selectedItems.value, ...ids])];
}
async function batchMoveTo(destinationId: string) {
  if (moving.value || !selectedItems.value.length) return;
  moving.value = true;
  try {
    await api.moveDesktopCardItems(cardId, selectedItems.value, destinationId);
    selectedItems.value = [];
    batchMode.value = false;
    await loadCard();
  } catch (e) {
    error.value = `批量移动失败：${String(e)}`;
  } finally {
    moving.value = false;
  }
}
// 排序只改变卡片内顺序；添加时间使用条目创建时间（加入卡片时生成，可靠）。
const kindRank = (kind: string) =>
  kind === 'app' ? 0 : kind === 'web' ? 1 : kind === 'file' ? 2 : 3;
async function sortItemsBy(field: 'name' | 'kind' | 'created') {
  const compare = (a: DesktopCardItem, b: DesktopCardItem) => {
    if (field === 'kind')
      return kindRank(a.kind) - kindRank(b.kind) || a.name.localeCompare(b.name, 'zh-CN');
    if (field === 'created') return a.created_at.localeCompare(b.created_at);
    return a.name.localeCompare(b.name, 'zh-CN');
  };
  try {
    await api.reorderDesktopCardItems(
      cardId,
      [...(card.value?.items ?? [])].sort(compare).map((item) => item.id),
    );
    await loadCard();
  } catch (e) {
    error.value = `排序失败：${String(e)}`;
  }
}
const openContextMenu = ref<string | null>(null);
let menuWindowSize: { width: number; height: number } | null = null;
let menuTransition = Promise.resolve();
const pinned = ref(false);
const pinChanging = ref(false);
const searchQuery = ref('');
const searchInput = ref<ComponentPublicInstance | null>(null);
const renameOpen = ref(false);
const renameTitle = ref('');
const renameInput = ref<ComponentPublicInstance | null>(null);
const renameSaving = ref(false);
const deleteOpen = ref(false);
const autoFit = ref(true);
const adaptiveHeight = ref(true);
const itemView = ref<'grid' | 'list'>('grid');
const itemIconSize = ref<DesktopCardIconSize>('medium');
const expanded = ref(false);
const manuallyCollapsed = ref(false);
const collapsed = computed(() => (autoFit.value ? !expanded.value : manuallyCollapsed.value));
let collapseTimer: ReturnType<typeof setTimeout> | undefined;
let pointerInside = false;
const headerRef = ref<HTMLElement | null>(null);
const sectionRef = ref<HTMLElement | null>(null);
const gridRef = ref<HTMLElement | null>(null);
let fitTimer: ReturnType<typeof setTimeout> | undefined;

const previewItems = ref<DesktopCardItem[] | null>(null);
const filteredItems = computed<DesktopCardItem[]>(() => {
  const items = previewItems.value ?? card.value?.items ?? [];
  const query = searchQuery.value.trim().toLowerCase();
  if (!query) return items;
  // 只按名称搜索；匹配 target 路径会让不含关键词的条目（如路径里带 op 的 Kimi Code）意外命中。
  return items.filter((item) => item.name.toLowerCase().includes(query));
});

const opacityClass = computed(() => {
  const opacity = card.value?.style.opacity ?? 'frosted';
  if (opacity === 'solid') return 'bg-card';
  if (opacity === 'translucent') return 'bg-card/45 backdrop-blur-sm';
  return 'bg-card/80 backdrop-blur-xl';
});
const itemGridClass = computed(() => {
  if (itemView.value === 'list') return 'grid-cols-1 gap-1';
  const size = itemIconSize.value;
  if (size === 'small') return 'grid-cols-[repeat(auto-fill,minmax(56px,1fr))] gap-0.5';
  if (size === 'large') return 'grid-cols-[repeat(auto-fill,minmax(96px,1fr))] gap-1.5';
  return 'grid-cols-[repeat(auto-fill,minmax(72px,1fr))] gap-1';
});
const itemIconClass = computed(() => {
  const size = itemView.value === 'list' ? 'medium' : itemIconSize.value;
  if (size === 'small') return 'size-6';
  if (size === 'large') return 'size-10';
  return 'size-8';
});

async function loadCard() {
  try {
    const [current, otherCards] = await api.getDesktopCard(cardId);
    if (disposed) return;
    destinations.value = otherCards;
    card.value = current;
    await nextTick();
    void updateWindowHeight();
  } catch (e) {
    if (!disposed) error.value = String(e);
  }
}

function startDrag(event: PointerEvent) {
  if (card.value?.locked) return;
  if (event.button !== 0) return;
  if ((event.target as HTMLElement).closest('button, input')) return;
  event.preventDefault();
  void getCurrentWindow().startDragging();
}

function startResize(event: PointerEvent) {
  if (card.value?.locked) return;
  if (event.button !== 0) return;
  event.preventDefault();
  // 自动伸缩时高度由内容决定，只允许拖动宽度。
  void getCurrentWindow().startResizeDragging(
    adaptiveHeight.value || collapsed.value ? 'East' : 'SouthEast',
  );
}

// 自动伸缩：高度 = 标题栏 + 内容区自然高度。窗口较矮时条目会被压缩，
// 所以先把卡片临时撑到最大高度再量一次，量完立刻还原（同一帧内完成，不会闪烁）。
async function applyAutoFit(attempt = 0) {
  if (
    disposed ||
    openContextMenu.value ||
    menuWindowSize ||
    !card.value ||
    collapsed.value ||
    !adaptiveHeight.value
  )
    return;
  const current = getCurrentWindow();
  const inner = await current.innerSize().catch(() => null);
  const section = sectionRef.value;
  if (!inner || inner.width === 0 || inner.height === 0 || !section) {
    if (attempt < 8) scheduleAutoFit(120, attempt + 1);
    return;
  }
  const previous = section.style.height;
  section.style.height = '800px';
  const header = headerRef.value?.offsetHeight ?? 0;
  const grid = gridRef.value;
  const content = grid ? grid.offsetHeight : 0;
  section.style.height = previous;
  const empty = !card.value.items.length || !filteredItems.value.length;
  if (header === 0 || (!empty && content === 0)) {
    if (attempt < 8) scheduleAutoFit(120, attempt + 1);
    return;
  }
  // 内容区上下内边距 20 + 卡片外内边距 12 + 边框 2。
  const target = Math.min(
    800,
    Math.max(120, Math.round(empty ? header + 184 : header + content + 34)),
  );
  const scale = window.devicePixelRatio || 1;
  if (Math.abs(inner.height / scale - target) < 1) return;
  await current.setSize(new LogicalSize(inner.width / scale, target)).catch(() => {});
  // 缩放后布局可能还没更新，再校验一次收敛。
  if (attempt < 4) scheduleAutoFit(160, attempt + 1);
}

function scheduleAutoFit(delay = 120, attempt = 0) {
  if (fitTimer) clearTimeout(fitTimer);
  fitTimer = setTimeout(() => void applyAutoFit(attempt), delay);
}

// 关闭自动伸缩时回到用户手动调整过的高度。
async function restoreManualSize() {
  const stored = card.value;
  if (!stored) return;
  const current = getCurrentWindow();
  const inner = await current.innerSize().catch(() => null);
  if (!inner) return;
  const scale = window.devicePixelRatio || 1;
  await current
    .setSize(new LogicalSize(inner.width / scale, stored.height / scale))
    .catch(() => {});
}

async function updateWindowHeight() {
  if (!card.value || disposed) return;
  if (collapsed.value) {
    if (fitTimer) clearTimeout(fitTimer);
    const current = getCurrentWindow();
    const inner = await current.innerSize().catch(() => null);
    if (!inner || disposed || !collapsed.value) return;
    const scale = window.devicePixelRatio || 1;
    await current
      .setSize(new LogicalSize(inner.width / scale, (headerRef.value?.offsetHeight ?? 48) + 14))
      .catch(() => {});
  } else if (adaptiveHeight.value) {
    await nextTick();
    await applyAutoFit();
  } else {
    await restoreManualSize();
  }
}

function toggleCollapsed() {
  manuallyCollapsed.value = !manuallyCollapsed.value;
  void updateWindowHeight();
}

function expandCard() {
  if (collapseTimer) clearTimeout(collapseTimer);
  if (!autoFit.value || expanded.value) return;
  expanded.value = true;
  void updateWindowHeight();
}

function onCardEnter() {
  pointerInside = true;
  if (collapseTimer) clearTimeout(collapseTimer);
}

function scheduleCollapse() {
  pointerInside = false;
  if (!autoFit.value) return;
  if (collapseTimer) clearTimeout(collapseTimer);
  collapseTimer = setTimeout(() => {
    if (
      renameOpen.value ||
      deleteOpen.value ||
      searchOpen.value ||
      batchMode.value ||
      dropHint.value ||
      document.querySelector('[data-state="open"][role="menu"]')
    ) {
      if (!pointerInside) scheduleCollapse();
      return;
    }
    if (pointerInside) return;
    expanded.value = false;
    void updateWindowHeight();
  }, 250);
}

function scheduleGeometrySave() {
  if (openContextMenu.value || menuWindowSize) return;
  if (geometryTimer) clearTimeout(geometryTimer);
  geometryTimer = setTimeout(async () => {
    if (settings?.desktop_cards?.allow_overlap === false) {
      try {
        await api.avoidDesktopCardOverlap();
        const position = await getCurrentWindow().outerPosition();
        lastGeometry.x = position.x;
        lastGeometry.y = position.y;
      } catch (e) {
        if (!disposed) error.value = String(e);
        if (card.value && (lastGeometry.x !== card.value.x || lastGeometry.y !== card.value.y)) {
          await getCurrentWindow()
            .setPosition(new PhysicalPosition(card.value.x, card.value.y))
            .catch(() => {});
        }
        return;
      }
    }
    // 自动伸缩时高度来自内容，不能覆盖用户之前保存的手动高度。
    const width = lastGeometry.width;
    const height =
      adaptiveHeight.value || collapsed.value
        ? (card.value?.height ?? lastGeometry.height)
        : lastGeometry.height;
    try {
      await api.saveDesktopCardGeometry(lastGeometry.x, lastGeometry.y, width, height);
      if (card.value) {
        card.value.x = lastGeometry.x;
        card.value.y = lastGeometry.y;
        card.value.width = width;
        card.value.height = height;
      }
    } catch (e) {
      if (!disposed) error.value = `保存卡片位置失败：${String(e)}`;
    }
  }, 400);
}

async function dropFiles(paths: string[]) {
  if (!card.value) return;
  try {
    const shortcuts = paths.filter((path) => /\.(lnk|url)$/i.test(path));
    const removeOriginal =
      shortcuts.length > 0 &&
      (await ask(
        `将 ${shortcuts.length} 个快捷方式复制到桌面卡片目录后，是否删除原快捷方式？\n选择“否”会保留原快捷方式。程序和文件本体不会删除。`,
        {
          title: '添加快捷方式',
          kind: 'warning',
          okLabel: '删除原快捷方式',
          cancelLabel: '保留原快捷方式',
        },
      ));
    const result = await api.dropDesktopCardItems(card.value.id, paths, removeOriginal);
    await loadCard();
    if (result.errors.length)
      error.value = `已添加 ${result.added} 个，部分项目需要注意：\n${result.errors.join('\n')}`;
  } catch (e) {
    if (!disposed) error.value = String(e);
  }
}

async function addFilesToCard(directory = false) {
  if (!card.value) return;
  try {
    await setInteractive(true);
    const paths = await open({ multiple: !directory, directory });
    if (!paths) return;
    await api.addDesktopCardItems(card.value.id, Array.isArray(paths) ? paths : [paths]);
    await loadCard();
  } catch (e) {
    error.value = String(e);
  } finally {
    await setInteractive(false);
  }
}

async function openItem(item: DesktopCardItem) {
  if (!card.value) return;
  try {
    await api.openDesktopCardItem(card.value.id, item.id);
  } catch (e) {
    if (!disposed) error.value = String(e);
  }
}

async function revealItem(item: DesktopCardItem) {
  try {
    await api.revealDesktopCardItem(cardId, item.id);
  } catch (e) {
    error.value = String(e);
  }
}
async function copyItem(item: DesktopCardItem) {
  try {
    await navigator.clipboard.writeText(item.target);
  } catch (e) {
    error.value = `复制失败：${String(e)}`;
  }
}
async function moveItem(item: DesktopCardItem, destination: string, before?: string) {
  try {
    await api.moveDesktopCardItems(cardId, [item.id], destination, before);
    await loadCard();
  } catch (e) {
    error.value = `移动失败：${String(e)}`;
  }
}

const itemDrag = ref<{ itemId: string } | null>(null);
const itemDropTarget = ref<{ id: string; after: boolean } | null>(null);
const undoMove = ref<{ itemId: string; destinationId: string; beforeId?: string } | null>(null);
let itemPointer: {
  id: string;
  pointer: number;
  x: number;
  y: number;
  element: HTMLElement;
  ghost: HTMLElement | null;
  offsetX: number;
  offsetY: number;
} | null = null;
function startItemPress(item: DesktopCardItem, event: PointerEvent) {
  if (event.button !== 0 || searchQuery.value.trim() || batchMode.value) return;
  const element = event.currentTarget as HTMLElement;
  itemPointer = {
    id: item.id,
    pointer: event.pointerId,
    x: event.clientX,
    y: event.clientY,
    element,
    ghost: null,
    offsetX: event.clientX - element.getBoundingClientRect().left,
    offsetY: event.clientY - element.getBoundingClientRect().top,
  };
  itemPointer.element.setPointerCapture(event.pointerId);
}
function moveItemPointer(event: PointerEvent) {
  const drag = itemPointer;
  if (!drag || event.pointerId !== drag.pointer) return;
  if (!itemDrag.value && Math.hypot(event.clientX - drag.x, event.clientY - drag.y) < 5) return;
  event.preventDefault();
  if (!itemDrag.value) {
    itemDrag.value = { itemId: drag.id };
    previewItems.value = [...(card.value?.items ?? [])];
    const source = document.querySelector<HTMLElement>(`[data-card-item="${CSS.escape(drag.id)}"]`);
    if (source) {
      const rect = source.getBoundingClientRect();
      drag.ghost = source.cloneNode(true) as HTMLElement;
      Object.assign(drag.ghost.style, {
        position: 'fixed',
        left: '0',
        top: '0',
        width: `${rect.width}px`,
        height: `${rect.height}px`,
        pointerEvents: 'none',
        zIndex: '9999',
        opacity: '0.9',
        background: 'var(--card)',
        boxShadow: '0 8px 24px #0003',
      });
      document.body.appendChild(drag.ghost);
    }
  }
  if (drag.ghost)
    drag.ghost.style.transform = `translate(${event.clientX - drag.offsetX}px, ${event.clientY - drag.offsetY}px)`;
  const grid = gridRef.value;
  if (grid) {
    const bounds = grid.getBoundingClientRect();
    if (event.clientY < bounds.top + 28) grid.scrollTop -= 12;
    else if (event.clientY > bounds.bottom - 28) grid.scrollTop += 12;
  }
  const target = document
    .elementFromPoint(event.clientX, event.clientY)
    ?.closest<HTMLElement>('[data-card-item]');
  if (!target || target.dataset.cardItem === drag.id || !target.dataset.cardItem) {
    itemDropTarget.value = null;
    return;
  }
  const rect = target.getBoundingClientRect();
  const after =
    itemView.value === 'list'
      ? event.clientY > rect.top + rect.height / 2
      : event.clientX > rect.left + rect.width / 2;
  itemDropTarget.value = { id: target.dataset.cardItem, after };
  const items = [...(previewItems.value ?? [])];
  const from = items.findIndex((item) => item.id === drag.id);
  const moving = items.splice(from, 1)[0];
  const index = items.findIndex((item) => item.id === target.dataset.cardItem);
  if (moving && index >= 0) {
    items.splice(index + (after ? 1 : 0), 0, moving);
    previewItems.value = items;
  }
}
async function endItemPointer(event: PointerEvent) {
  const drag = itemPointer;
  if (!drag || event.pointerId !== drag.pointer) return;
  const order = previewItems.value?.map((item) => item.id);
  const original = card.value?.items.map((item) => item.id) ?? [];
  const x = Math.round(lastGeometry.x + event.clientX * (window.devicePixelRatio || 1));
  const y = Math.round(lastGeometry.y + event.clientY * (window.devicePixelRatio || 1));
  const moving = itemDrag.value !== null;
  itemPointer = null;
  if (drag.element.hasPointerCapture(drag.pointer))
    drag.element.releasePointerCapture(drag.pointer);
  drag.ghost?.remove();
  itemDrag.value = null;
  itemDropTarget.value = null;
  const destination =
    event.type !== 'pointercancel' && moving
      ? await api.desktopCardTargetAt(cardId, x, y).catch(() => null)
      : null;
  if (destination) {
    previewItems.value = null;
    const beforeId = original[original.indexOf(drag.id) + 1];
    void api
      .moveDesktopCardItems(cardId, [drag.id], destination)
      .then(async () => {
        undoMove.value = { itemId: drag.id, destinationId: destination, beforeId };
        await loadCard();
      })
      .catch((e) => {
        error.value = `移动失败：${String(e)}`;
      });
    return;
  }
  if (
    event.type === 'pointercancel' ||
    !order ||
    order.every((id, index) => id === original[index])
  ) {
    previewItems.value = null;
    return;
  }
  void api
    .reorderDesktopCardItems(cardId, order)
    .then(async () => {
      undoMove.value = null;
      await loadCard();
    })
    .catch((e) => {
      error.value = `排序失败：${String(e)}`;
    })
    .finally(() => {
      previewItems.value = null;
    });
}

async function undoItemMove() {
  const move = undoMove.value;
  if (!move) return;
  try {
    await api.moveDesktopCardItems(move.destinationId, [move.itemId], cardId, move.beforeId);
    undoMove.value = null;
    await loadCard();
  } catch (e) {
    error.value = `撤销移动失败：${String(e)}`;
  }
}

async function openCardSettings() {
  try {
    await api.openMainPage('settings', 'desktop-cards');
  } catch (e) {
    if (!disposed) error.value = String(e);
  }
}

async function removeItem(item: DesktopCardItem) {
  if (!card.value) return;
  try {
    await api.removeDesktopCardItem(card.value.id, item.id);
    await loadCard();
  } catch (e) {
    if (!disposed) error.value = String(e);
  }
}

async function relocateItem(item: DesktopCardItem, directory: boolean) {
  if (!card.value) return;
  try {
    await setInteractive(true);
    const path = await open({ directory, multiple: false });
    if (!path || Array.isArray(path)) return;
    await api.relocateDesktopCardItem(card.value.id, item.id, path);
    await loadCard();
  } catch (e) {
    if (!disposed) error.value = `重新定位失败：${String(e)}`;
  } finally {
    await setInteractive(false);
  }
}

async function setInteractive(active: boolean) {
  try {
    await api.setDesktopCardInteractive(active);
  } catch (e) {
    if (!disposed) error.value = `切换输入模式失败：${String(e)}`;
  }
}

function setContextMenu(id: string, open: boolean) {
  if (open) {
    if (geometryTimer) clearTimeout(geometryTimer);
    openContextMenu.value = id;
  } else if (openContextMenu.value === id) openContextMenu.value = null;
  menuTransition = menuTransition
    .then(async () => {
      if (openContextMenu.value) {
        if (!menuWindowSize) {
          await setInteractive(true);
          const size = await getCurrentWindow().innerSize();
          const scale = window.devicePixelRatio || 1;
          menuWindowSize = { width: size.width / scale, height: size.height / scale };
          if (menuWindowSize.height < 260) {
            if (sectionRef.value) sectionRef.value.style.height = `${menuWindowSize.height - 12}px`;
            await getCurrentWindow().setSize(new LogicalSize(menuWindowSize.width, 260));
          }
        }
      } else if (menuWindowSize) {
        const size = menuWindowSize;
        await getCurrentWindow().setSize(new LogicalSize(size.width, size.height));
        if (sectionRef.value) sectionRef.value.style.height = '';
        menuWindowSize = null;
        if (!searchOpen.value && !renameOpen.value) await setInteractive(false);
      }
    })
    .catch((e) => {
      if (!disposed) error.value = String(e);
    });
}

async function togglePin() {
  if (pinChanging.value) return;
  pinChanging.value = true;
  try {
    const next = !pinned.value;
    await getCurrentWindow().setAlwaysOnTop(next);
    pinned.value = next;
    if (!next && !searchOpen.value && !renameOpen.value) await setInteractive(false);
  } catch (e) {
    if (!disposed) error.value = `切换置顶失败：${String(e)}`;
  } finally {
    pinChanging.value = false;
  }
}

async function toggleSearch() {
  if (searchOpen.value) {
    closeSearch();
    return;
  }
  if (manuallyCollapsed.value && !autoFit.value) {
    manuallyCollapsed.value = false;
    await updateWindowHeight();
  }
  searchOpen.value = true;
  await setInteractive(true);
  await nextTick();
  (searchInput.value as unknown as { focus: () => void } | null)?.focus();
}

function closeSearch() {
  if (!searchOpen.value) return;
  searchOpen.value = false;
  searchQuery.value = '';
  void setInteractive(false);
}

async function startRename() {
  if (!card.value) return;
  renameTitle.value = card.value.title;
  renameOpen.value = true;
  await setInteractive(true);
  await nextTick();
  (renameInput.value as unknown as { focus: () => void } | null)?.focus();
}

async function confirmRename() {
  const title = renameTitle.value.trim();
  if (!card.value || !title || renameSaving.value) return;
  renameSaving.value = true;
  try {
    await api.renameDesktopCard(card.value.id, title);
    renameOpen.value = false;
    await loadCard();
  } catch (e) {
    if (!disposed) error.value = String(e);
  } finally {
    renameSaving.value = false;
  }
}

async function removeCard() {
  if (!card.value) return;
  try {
    await api.deleteDesktopCard(card.value.id);
  } catch (e) {
    if (!disposed) error.value = String(e);
  }
}

async function toggleLock() {
  if (!card.value) return;
  try {
    await api.setDesktopCardLocked(card.value.id, !card.value.locked);
    await loadCard();
  } catch (e) {
    error.value = String(e);
  }
}

async function refreshSettings() {
  try {
    const next = (await api.bootstrap()).settings;
    if (disposed) return;
    if (!settings) removers.push(watchSystemTheme(() => settings ?? next));
    settings = next;
    const nextAutoFit = next.desktop_cards?.auto_fit !== false;
    const nextAdaptiveHeight = next.desktop_cards?.adaptive_height !== false;
    const autoFitChanged = autoFit.value !== nextAutoFit;
    autoFit.value = nextAutoFit;
    if (autoFitChanged) manuallyCollapsed.value = false;
    adaptiveHeight.value = nextAdaptiveHeight;
    itemView.value = next.desktop_cards?.item_view === 'list' ? 'list' : 'grid';
    itemIconSize.value = next.desktop_cards?.item_icon_size ?? 'medium';
    if (autoFitChanged || !nextAutoFit) expanded.value = !nextAutoFit;
    if (!nextAutoFit && !nextAdaptiveHeight && !manuallyCollapsed.value) void restoreManualSize();
    applySettings(settings);
    await nextTick();
    void updateWindowHeight();
  } catch (e) {
    if (!disposed) error.value = String(e);
  }
}

watch(renameOpen, (open) => {
  if (!open) void setInteractive(false);
});
// 搜索会改变可见条目数量，自动伸缩时高度随之变化。
watch(searchQuery, async () => {
  await nextTick();
  void applyAutoFit();
});

onMounted(async () => {
  const current = getCurrentWindow();
  try {
    const [moved, resized, changed, themeChanged, dropListener, focusListener] = await Promise.all([
      current.onMoved((event) => {
        lastGeometry.x = event.payload.x;
        lastGeometry.y = event.payload.y;
        scheduleGeometrySave();
      }),
      current.onResized((event) => {
        lastGeometry.width = event.payload.width;
        lastGeometry.height = event.payload.height;
        scheduleGeometrySave();
        // 宽度变化会改变每行可放下的条目数，自动伸缩需要重新贴合高度。
        if (adaptiveHeight.value && !collapsed.value) scheduleAutoFit();
      }),
      listen('lumo-cards-changed', () => void loadCard()),
      listen('lumo-settings-changed', () => void refreshSettings()),
      current.onDragDropEvent((event) => {
        const payload = event.payload;
        if (payload.type === 'enter') {
          dropHint.value = true;
        } else if (payload.type === 'drop') {
          dropHint.value = false;
          void dropFiles(payload.paths);
        } else if (payload.type === 'leave') {
          dropHint.value = false;
        }
      }),
      current.onFocusChanged((event) => {
        if (!event.payload) {
          if (searchOpen.value) closeSearch();
          if (openContextMenu.value) setContextMenu(openContextMenu.value, false);
        }
      }),
    ]);
    if (disposed) {
      [moved, resized, changed, themeChanged, dropListener, focusListener].forEach((remove) =>
        remove(),
      );
      return;
    }
    removers.push(moved, resized, changed, themeChanged, dropListener, focusListener);
    const removeSnap = await listen<{ x: string | null; y: string | null }>(
      'lumo-card-snap',
      (event) => {
        snapGuide.value = event.payload;
      },
    );
    if (disposed) removeSnap();
    else removers.push(removeSnap);
  } catch (e) {
    if (!disposed) error.value = String(e);
  }
  const position = await current.outerPosition().catch(() => null);
  const size = await current.outerSize().catch(() => null);
  if (position) {
    lastGeometry.x = position.x;
    lastGeometry.y = position.y;
  }
  if (size) {
    lastGeometry.width = size.width;
    lastGeometry.height = size.height;
  }
  await refreshSettings();
  await loadCard();
});
onUnmounted(() => {
  disposed = true;
  if (geometryTimer) clearTimeout(geometryTimer);
  if (fitTimer) clearTimeout(fitTimer);
  if (collapseTimer) clearTimeout(collapseTimer);
  itemPointer?.ghost?.remove();
  itemDrag.value = null;
  itemDropTarget.value = null;
  removers.forEach((remove) => remove());
});
</script>

<template>
  <div class="h-dvh w-full p-1.5">
    <ContextMenu :open="openContextMenu === 'card'" @update:open="setContextMenu('card', $event)">
      <ContextMenuTrigger as-child>
        <section
          v-if="card"
          ref="sectionRef"
          class="relative flex h-full w-full flex-col overflow-hidden rounded-2xl border text-foreground shadow-xl"
          @pointerenter="onCardEnter"
          @pointerleave="scheduleCollapse"
          :class="[
            opacityClass,
            dropHint ? 'border-primary ring-2 ring-primary/60' : 'border-border',
          ]"
        >
          <header
            ref="headerRef"
            class="flex h-12 shrink-0 select-none items-center gap-1.5 px-4"
            :class="{ 'border-b border-border/60': !collapsed }"
            @pointerenter="expandCard"
            @pointerdown="startDrag"
          >
            <span v-if="card.emoji" class="mr-1 shrink-0 text-sm leading-none" aria-hidden="true">{{
              card.emoji
            }}</span>
            <component
              v-else-if="desktopCardIcon(card.icon)"
              :is="desktopCardIcon(card.icon)"
              class="mr-1 size-4 shrink-0 text-primary"
            />
            <template v-if="searchOpen">
              <Input
                ref="searchInput"
                v-model="searchQuery"
                class="h-7 min-w-0 flex-1 text-sm"
                placeholder="搜索卡片条目"
                aria-label="搜索卡片条目"
                @pointerdown.stop
                @keydown.esc="closeSearch"
              />
              <Button
                variant="ghost"
                size="icon-sm"
                aria-label="关闭搜索"
                title="关闭搜索"
                @pointerdown.stop
                @click="closeSearch"
                ><X
              /></Button>
            </template>
            <template v-else>
              <template v-if="renameOpen">
                <Input
                  ref="renameInput"
                  v-model="renameTitle"
                  class="h-7 min-w-0 flex-1 text-sm"
                  aria-label="卡片名称"
                  maxlength="60"
                  @pointerdown.stop
                  @keydown.enter.prevent="confirmRename"
                  @keydown.esc="renameOpen = false"
                />
                <Button
                  variant="ghost"
                  size="icon-xs"
                  aria-label="保存卡片名称"
                  title="保存"
                  :disabled="renameSaving || !renameTitle.trim()"
                  @click="confirmRename"
                  ><Save
                /></Button>
              </template>
              <h1 v-else class="min-w-0 flex-1 truncate text-sm font-semibold">{{ card.title }}</h1>
              <span class="shrink-0 text-sm">{{ card.items.length }} 项</span>
              <Button
                variant="ghost"
                size="icon-sm"
                :aria-pressed="searchOpen"
                aria-label="搜索卡片条目"
                title="搜索"
                @click="toggleSearch"
                ><Search
              /></Button>
              <Button
                variant="ghost"
                size="icon-sm"
                :aria-label="pinned ? '取消置顶' : '置顶卡片'"
                :aria-pressed="pinned"
                :disabled="pinChanging"
                @click="togglePin"
                ><component :is="pinned ? PinOff : Pin" :class="pinned ? 'text-primary' : ''"
              /></Button>
              <Button
                v-if="!autoFit"
                variant="ghost"
                size="icon-sm"
                :aria-label="manuallyCollapsed ? '展开卡片' : '折叠卡片'"
                :aria-expanded="!manuallyCollapsed"
                @click="toggleCollapsed"
                ><component :is="manuallyCollapsed ? ChevronDown : ChevronUp"
              /></Button>
              <DropdownMenu>
                <DropdownMenuTrigger as-child
                  ><Button variant="ghost" size="icon-sm" aria-label="更多操作"
                    ><Ellipsis
                  /></Button>
                </DropdownMenuTrigger>
                <DropdownMenuContent align="end" class="w-44">
                  <DropdownMenuItem @click="toggleBatchMode"
                    ><Check data-icon="inline-start" />{{
                      batchMode ? '退出批量管理' : '批量管理条目'
                    }}</DropdownMenuItem
                  >
                  <DropdownMenuItem @click="sortItemsBy('name')">按名称排序</DropdownMenuItem>
                  <DropdownMenuItem @click="sortItemsBy('kind')">按类型排序</DropdownMenuItem>
                  <DropdownMenuItem @click="sortItemsBy('created')"
                    >按添加时间排序</DropdownMenuItem
                  >
                  <DropdownMenuItem @click="startRename"
                    ><Pencil data-icon="inline-start" />重命名卡片</DropdownMenuItem
                  >
                  <DropdownMenuItem @click="toggleLock"
                    ><component :is="card.locked ? LockOpen : Lock" data-icon="inline-start" />{{
                      card.locked ? '解锁位置' : '锁定位置'
                    }}</DropdownMenuItem
                  >
                  <DropdownMenuItem @click="loadCard"
                    ><RefreshCw data-icon="inline-start" />刷新</DropdownMenuItem
                  >
                  <DropdownMenuItem @click="openCardSettings"
                    ><LayoutGrid data-icon="inline-start" />打开设置</DropdownMenuItem
                  >
                  <DropdownMenuSeparator />
                  <DropdownMenuItem variant="destructive" @click="deleteOpen = true"
                    ><Trash2 data-icon="inline-start" />删除卡片</DropdownMenuItem
                  >
                </DropdownMenuContent>
              </DropdownMenu>
            </template>
          </header>
          <div
            v-if="batchMode && !collapsed"
            class="flex shrink-0 flex-wrap items-center gap-2 border-b border-border/60 px-3 py-1.5 text-xs"
          >
            <span>已选 {{ selectedItems.length }} / {{ card.items.length }} 项</span>
            <Button variant="ghost" size="sm" @click="toggleSelectAll">{{
              allSelected ? '取消全选' : '全选'
            }}</Button>
            <DropdownMenu v-if="destinations.length">
              <DropdownMenuTrigger as-child
                ><Button variant="outline" size="sm" :disabled="!selectedItems.length || moving"
                  >移动到其他卡片</Button
                ></DropdownMenuTrigger
              >
              <DropdownMenuContent>
                <DropdownMenuItem
                  v-for="destination in destinations"
                  :key="destination.id"
                  :disabled="moving"
                  @click="batchMoveTo(destination.id)"
                  >{{ destination.title }}</DropdownMenuItem
                >
              </DropdownMenuContent>
            </DropdownMenu>
            <Button class="ml-auto" variant="secondary" size="sm" @click="toggleBatchMode"
              >完成</Button
            >
          </div>
          <div v-show="!collapsed" class="min-h-0 flex-1 overflow-hidden p-2.5">
            <div
              v-if="!card.items.length"
              class="flex h-full flex-col items-center justify-center gap-2 rounded-xl border border-dashed border-border/70 p-4 text-center text-sm text-muted-foreground"
            >
              将桌面文件拖到这里
              <span class="text-xs">桌面文件会移入卡片；其他位置的文件保留原位</span>
              <div class="flex gap-2">
                <Button variant="outline" size="sm" @click="addFilesToCard(false)">添加文件</Button>
                <Button variant="outline" size="sm" @click="addFilesToCard(true)"
                  >添加文件夹</Button
                >
              </div>
            </div>
            <template v-else-if="!filteredItems.length">
              <p class="flex h-full items-center justify-center text-sm text-muted-foreground">
                没有匹配「{{ searchQuery.trim() }}」的条目
              </p>
            </template>
            <div
              v-else
              ref="gridRef"
              :class="itemGridClass"
              class="grid max-h-full content-start overflow-y-auto p-1"
              @pointermove="moveItemPointer"
              @pointerup="endItemPointer"
              @pointercancel="endItemPointer"
            >
              <TransitionGroup name="card-items" tag="div" class="contents">
                <ContextMenu
                  v-for="item in filteredItems"
                  :key="item.id"
                  :open="openContextMenu === item.id"
                  @update:open="setContextMenu(item.id, $event)"
                >
                  <ContextMenuTrigger as-child>
                    <div
                      class="group relative flex min-w-0 select-none items-center gap-1 rounded-lg border border-transparent p-2 transition-colors hover:border-border hover:bg-accent"
                      :class="[
                        itemView === 'list' ? 'flex-row' : 'flex-col',
                        itemDrag?.itemId === item.id ? 'opacity-40' : '',
                        itemDropTarget?.id === item.id && itemDrag?.itemId !== item.id
                          ? itemDropTarget.after
                            ? 'border-r-2 border-r-primary'
                            : 'border-l-2 border-l-primary'
                          : '',
                        batchMode && selectedSet.has(item.id)
                          ? 'border-primary bg-primary/10 ring-1 ring-primary'
                          : '',
                      ]"
                      :data-card-item="item.id"
                      :aria-pressed="batchMode ? selectedSet.has(item.id) : undefined"
                      @pointerdown="startItemPress(item, $event)"
                      @click="batchMode && toggleSelect(item.id)"
                      @dblclick="!batchMode && openItem(item)"
                      @dragstart.prevent
                    >
                      <span
                        v-if="batchMode"
                        class="absolute left-1 top-1 z-10 flex size-4 items-center justify-center rounded-full border"
                        :class="
                          selectedSet.has(item.id)
                            ? 'border-primary bg-primary text-primary-foreground'
                            : 'border-border bg-background'
                        "
                        aria-hidden="true"
                        ><Check v-if="selectedSet.has(item.id)" class="size-3"
                      /></span>
                      <button
                        class="flex min-w-0 w-full items-center gap-1"
                        :class="itemView === 'list' ? 'flex-row text-left' : 'flex-col'"
                        :aria-label="item.name"
                        @keydown.enter.prevent="!batchMode && openItem(item)"
                      >
                        <img
                          v-if="item.icon_data"
                          draggable="false"
                          :src="item.icon_data"
                          alt=""
                          :class="itemIconClass"
                          class="shrink-0 rounded object-contain"
                        />
                        <AppWindow
                          v-else-if="item.kind === 'app'"
                          :class="itemIconClass"
                          class="shrink-0 text-muted-foreground"
                        />
                        <Globe
                          v-else-if="item.kind === 'web'"
                          :class="itemIconClass"
                          class="shrink-0 text-muted-foreground"
                        />
                        <FileText
                          v-else
                          :class="itemIconClass"
                          class="shrink-0 text-muted-foreground"
                        />
                        <span
                          class="min-w-0 w-full truncate text-xs"
                          :class="itemView === 'list' ? 'text-left' : 'text-center'"
                          :title="item.name"
                          >{{ item.name }}</span
                        >
                        <span v-if="item.missing" class="text-xs text-destructive"
                          >已失效 · 文件不存在</span
                        >
                        <span
                          v-else-if="item.unresolved"
                          class="text-xs text-amber-600 dark:text-amber-400"
                          title="快捷方式存在，但无法解析出目标文件，请确认后重新定位或移除"
                          >无法确认</span
                        >
                        <span
                          v-if="item.recovery_state === 'conflict'"
                          class="text-xs text-destructive"
                          >原位置存在同名文件</span
                        >
                        <span
                          v-else-if="item.recovery_state === 'missing'"
                          class="text-xs text-destructive"
                          >卡片文件与原位置都未找到</span
                        >
                      </button>
                      <div
                        v-if="(item.missing || item.unresolved) && item.can_relocate"
                        class="flex flex-wrap justify-center gap-1 text-xs text-primary"
                      >
                        <button @click="relocateItem(item, false)" @dblclick.stop>
                          重新选择文件
                        </button>
                        <button @click="relocateItem(item, true)" @dblclick.stop>
                          重新选择文件夹
                        </button>
                      </div>
                      <p
                        v-else-if="(item.missing || item.unresolved) && !item.can_relocate"
                        class="text-center text-xs text-muted-foreground"
                      >
                        卡片管理的条目请移除后重新添加
                      </p>
                    </div>
                  </ContextMenuTrigger>
                  <ContextMenuContent class="max-h-none overflow-visible">
                    <ContextMenuItem @select="openItem(item)">打开</ContextMenuItem>
                    <ContextMenuItem
                      :disabled="item.kind === 'web' || item.missing"
                      @select="revealItem(item)"
                      >打开文件原位置</ContextMenuItem
                    >
                    <ContextMenuItem @select="copyItem(item)">复制路径</ContextMenuItem>
                    <ContextMenuSub v-if="destinations.length">
                      <ContextMenuSubTrigger>移动到其他卡片</ContextMenuSubTrigger>
                      <ContextMenuSubContent>
                        <ContextMenuItem
                          v-for="destination in destinations"
                          :key="destination.id"
                          @select="moveItem(item, destination.id)"
                          >{{ destination.title }}</ContextMenuItem
                        >
                      </ContextMenuSubContent>
                    </ContextMenuSub>
                    <ContextMenuItem @select="removeItem(item)">{{
                      item.managed ? '移回原位置' : '移除条目'
                    }}</ContextMenuItem>
                  </ContextMenuContent>
                </ContextMenu>
              </TransitionGroup>
            </div>
          </div>
          <Button
            v-if="undoMove"
            variant="secondary"
            size="sm"
            class="absolute bottom-2 right-3 z-20 shadow"
            @click="undoItemMove"
            >撤销移动</Button
          >
          <div
            v-if="!card.locked"
            class="absolute z-10"
            :class="
              adaptiveHeight || collapsed
                ? 'bottom-1/2 right-0 h-16 w-2 translate-y-1/2 cursor-ew-resize rounded-l bg-border/40'
                : 'bottom-0 right-0 size-5 cursor-nwse-resize'
            "
            aria-hidden="true"
            @pointerdown="startResize"
          />
          <div
            v-if="snapGuide.y === 'top'"
            class="pointer-events-none absolute inset-x-2 top-0 z-20 h-0.5 bg-primary"
          />
          <div
            v-if="snapGuide.y === 'bottom'"
            class="pointer-events-none absolute inset-x-2 bottom-0 z-20 h-0.5 bg-primary"
          />
          <div
            v-if="snapGuide.x === 'left'"
            class="pointer-events-none absolute inset-y-2 left-0 z-20 w-0.5 bg-primary"
          />
          <div
            v-if="snapGuide.x === 'right'"
            class="pointer-events-none absolute inset-y-2 right-0 z-20 w-0.5 bg-primary"
          />
        </section>
      </ContextMenuTrigger>
      <ContextMenuContent v-if="card" class="max-h-none overflow-visible">
        <ContextMenuItem @select="addFilesToCard(false)">添加文件</ContextMenuItem>
        <ContextMenuItem @select="toggleLock">{{
          card.locked ? '解锁位置' : '锁定位置'
        }}</ContextMenuItem>
        <ContextMenuItem @select="startRename">重命名卡片</ContextMenuItem>
        <ContextMenuItem @select="openCardSettings">打开设置</ContextMenuItem>
        <ContextMenuItem variant="destructive" @select="deleteOpen = true"
          >删除卡片</ContextMenuItem
        >
      </ContextMenuContent>
    </ContextMenu>
    <ConfirmDialog
      v-model:open="deleteOpen"
      title="删除桌面卡片"
      :description="`将删除桌面卡片「${card?.title ?? ''}」；有效的卡片快捷方式会移回桌面，失效的快捷方式会被清理，目标文件不受影响。旧版移入的文件会移回桌面，如有同名文件请先重命名。`"
      confirm-text="删除"
      destructive
      @confirm="removeCard"
    />
  </div>
</template>

<style scoped>
.card-items-move {
  transition: transform 160ms ease;
}
</style>
