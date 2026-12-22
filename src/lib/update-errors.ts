export function updateErrorMessage(error: unknown): string {
  const detail = String(error);
  if (/minisign|signature|public key|签名|公钥/i.test(detail)) {
    return `更新包签名或公钥验证失败，请稍后重试或前往发布页面手动下载安装。详情：${detail}`;
  }
  if (/network|connection|connect|timed?\s*out|dns|tls|网络|连接/i.test(detail)) {
    return `更新连接失败，请检查网络后重试。详情：${detail}`;
  }
  return `更新未完成：${detail}`;
}
