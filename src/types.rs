use std::collections::HashMap;

use crate::operate_pcd::PointXYZ;

#[derive(Debug)]
pub struct HeightStat {
    pub max_z: f32,
    pub min_z: f32,
    pub mean_z: f32,
    pub points: Vec<PointXYZ>,
}

#[derive(Debug)]
pub struct HeightStats {
    pub max_z: f32,
    pub min_z: f32,
    pub height_stats: HashMap<(i32, i32), HeightStat>,
}

#[derive(Debug, Clone)]
pub struct RemoveCondition {
    pub lower_z_density_threshold: f32,
    pub upper_z_density_threshold: f32,
}

#[derive(Debug, serde::Serialize)]
pub struct HeightMapJSON {
    pub grid_x: i32,
    pub grid_y: i32,
    pub max_z: f32,
    pub min_z: f32,
    pub mean_z: f32,
    pub points_num: usize,
}

pub struct ExtractParameters {
    pub min_z: f32,
    pub max_z: f32,
    pub threshold_01: f32,
    pub threshold_02: f32,
    pub epsilon: f32,
}