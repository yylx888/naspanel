/** 首次启动判断：没走过初始化向导就直接进向导页 */
const KEY = 'np-onboarded'

export function isOnboarded(): boolean {
  try {
    return localStorage.getItem(KEY) === '1'
  } catch {
    return true
  }
}

export function markOnboarded(): void {
  try {
    localStorage.setItem(KEY, '1')
  } catch {
    /* 隐私模式忽略 */
  }
}

/** 设置里"重新运行向导"用 */
export function resetOnboarding(): void {
  try {
    localStorage.removeItem(KEY)
  } catch {
    /* 忽略 */
  }
}
