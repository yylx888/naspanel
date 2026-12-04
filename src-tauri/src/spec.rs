//! 部署规格：一个模板可以包含多个容器（Immich 这种 server + db + redis + ml）。
//! 前端把「模板 + 用户选择的端口/路径/参数」拼成这个结构传进来。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PortMap {
    pub host: u16,
    pub container: u16,
    #[serde(default = "default_tcp")]
    pub protocol: String,
}

fn default_tcp() -> String {
    "tcp".to_string()
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VolumeMap {
    pub source: String,
    pub target: String,
    #[serde(default = "default_rw")]
    pub mode: String,
}

fn default_rw() -> String {
    "rw".to_string()
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthSpec {
    /// HTTP 健康检查路径，空则用 tcp
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub port: u16,
    #[serde(default = "default_start_period")]
    pub start_period: u32,
    /// 健康检查协议：空或 http，或 https（自签证书跳过校验）
    #[serde(default)]
    pub scheme: String,
}

fn default_start_period() -> u32 {
    60
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceSpec {
    /// compose 里的服务名，例如 immich-server / database
    pub name: String,
    /// 容器名，留空则由 compose 生成（不推荐，托管标签需要对账）
    #[serde(default)]
    pub container_name: String,
    pub image: String,
    #[serde(default)]
    pub ports: Vec<PortMap>,
    #[serde(default)]
    pub volumes: Vec<VolumeMap>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    #[serde(default)]
    pub health: Option<HealthSpec>,
    /// 依赖的服务名（compose 的 depends_on）
    #[serde(default)]
    pub depends_on: Vec<String>,
    /// 覆盖镜像的 command
    #[serde(default)]
    pub command: Option<Vec<String>>,
    /// 以指定用户运行（如 "0:0"），留空用镜像默认
    #[serde(default)]
    pub user: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ConfigFile {
    /// 相对数据目录的路径，如 config/glance.yml
    pub path: String,
    pub content: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeploySpec {
    pub app_key: String,
    pub name: String,
    /// compose 项目名，固定 naspanel-<key>
    pub project: String,
    #[serde(default = "default_instance")]
    pub instance: String,
    /// 数据目录（宿主绝对路径）
    pub data_dir: String,
    /// 探测结果里的 compose 能力：v2 / v1 / none
    #[serde(default = "default_compose")]
    pub compose_mode: String,
    /// 部署前要创建的宿主目录
    #[serde(default)]
    pub create_dirs: Vec<String>,
    /// 一个或多个服务
    pub services: Vec<ServiceSpec>,
    /// 等健康检查时盯哪个容器（一般是主服务）
    #[serde(default)]
    pub primary_container: String,
    /// 安装前写入的配置文件（相对数据目录）
    #[serde(default)]
    pub configs: Vec<ConfigFile>,
    /// 模板自带完整 compose（支持宿主设备/套接字挂载）；非空时直接使用它
    #[serde(default)]
    pub compose_template: String,
    /// 占位符替换：{{KEY}} → 值（来自安装弹窗里用户填的参数）
    #[serde(default)]
    pub substitutions: std::collections::BTreeMap<String, String>,
    /// 是否走 NasPanel 镜像加速（Plus 功能）
    #[serde(default)]
    pub mirror: bool,
}

fn default_instance() -> String {
    "1".to_string()
}

fn default_compose() -> String {
    "v2".to_string()
}

impl DeploySpec {
    /// 模板 compose 里的宿主端口（取主服务第一个端口，未配置用 0）
    pub fn ports_host_port(&self) -> String {
        self.services
            .iter()
            .flat_map(|s| s.ports.iter())
            .next()
            .map(|p| p.host.to_string())
            .unwrap_or_else(|| "0".to_string())
    }

    pub fn restart_policy(&self) -> &'static str {
        "unless-stopped"
    }

    /// 主服务：优先按 primary_container 匹配，否则取第一个
    pub fn primary(&self) -> Option<&ServiceSpec> {
        self.services
            .iter()
            .find(|s| {
                !self.primary_container.is_empty() && s.container_name == self.primary_container
            })
            .or_else(|| self.services.first())
    }

    /// 所有镜像（拉取时逐个来）
    pub fn images(&self) -> Vec<String> {
        let mut v: Vec<String> = Vec::new();
        for s in &self.services {
            if !v.contains(&s.image) {
                v.push(s.image.clone());
            }
        }
        v
    }

    pub fn is_multi(&self) -> bool {
        self.services.len() > 1
    }
}
