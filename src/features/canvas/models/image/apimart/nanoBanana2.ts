import type { ImageModelDefinition } from '../../types';

export const APIMART_NANO_BANANA2_MODEL_ID = 'apimart/gemini-3.1-flash-image-preview';

const APIMART_NANO_BANANA2_ASPECT_RATIOS = [
  'auto',
  '1:1',
  '3:2',
  '2:3',
  '4:3',
  '3:4',
  '5:4',
  '4:5',
  '16:9',
  '9:16',
  '21:9',
  '1:4',
  '4:1',
  '1:8',
  '8:1',
] as const;

export const imageModel: ImageModelDefinition = {
  id: APIMART_NANO_BANANA2_MODEL_ID,
  mediaType: 'image',
  displayName: 'Nano Banana2',
  providerId: 'apimart',
  description: 'APIMart · Nano Banana2 (Gemini 3.1 Flash) 图像生成，支持极端宽高比和 Google Search 增强',
  eta: '30-60s',
  expectedDurationMs: 60000,
  defaultAspectRatio: '1:1',
  defaultResolution: '1K',
  aspectRatios: APIMART_NANO_BANANA2_ASPECT_RATIOS.map((value) => ({ value, label: value })),
  resolutions: [
    { value: '0.5K', label: '0.5K' },
    { value: '1K', label: '1K' },
    { value: '2K', label: '2K' },
    { value: '4K', label: '4K' },
  ],
  extraParamsSchema: [
    {
      key: 'google_search',
      label: 'Google 搜索增强',
      type: 'boolean',
      description: '启用 Google 文字搜索来辅助生成图片',
      defaultValue: false,
    },
    {
      key: 'google_image_search',
      label: 'Google 图片搜索',
      type: 'boolean',
      description: '启用 Google 图片搜索来辅助生成（需同时开启 Google 搜索增强）',
      defaultValue: false,
    },
  ],
  defaultExtraParams: {
    google_search: false,
    google_image_search: false,
  },
  resolveRequest: ({ referenceImageCount }) => ({
    requestModel: 'gemini-3.1-flash-image-preview',
    modeLabel: referenceImageCount > 0 ? '编辑模式' : '生成模式',
  }),
};
