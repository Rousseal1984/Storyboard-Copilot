import type { ImageModelDefinition } from '../../types';

export const APIMART_GPT_IMAGE_2_MODEL_ID = 'apimart/gpt-image-2';

const APIMART_GPT_IMAGE_2_ASPECT_RATIOS = [
  '1:1',
  '3:2',
  '2:3',
  '4:3',
  '3:4',
  '5:4',
  '4:5',
  '16:9',
  '9:16',
  '2:1',
  '1:2',
  '3:1',
  '1:3',
  '21:9',
  '9:21',
] as const;

export const imageModel: ImageModelDefinition = {
  id: APIMART_GPT_IMAGE_2_MODEL_ID,
  mediaType: 'image',
  displayName: 'GPT-Image-2',
  providerId: 'apimart',
  description: 'APIMart · GPT-Image-2 图像生成，支持文生图和图生图',
  eta: '30-60s',
  expectedDurationMs: 60000,
  defaultAspectRatio: '1:1',
  defaultResolution: '1k',
  aspectRatios: APIMART_GPT_IMAGE_2_ASPECT_RATIOS.map((value) => ({ value, label: value })),
  resolutions: [
    { value: '1k', label: '1k' },
    { value: '2k', label: '2k' },
    { value: '4k', label: '4k' },
  ],
  resolveRequest: ({ referenceImageCount }) => ({
    requestModel: 'gpt-image-2',
    modeLabel: referenceImageCount > 0 ? '编辑模式' : '生成模式',
  }),
};
