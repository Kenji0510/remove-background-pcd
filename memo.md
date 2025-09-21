# aa
## Ryzen9 7950x
```bash
    Finished `release` profile [optimized] target(s) in 0.32s
     Running `target/release/pcd-vulkano`
Loaded 53257 points from data/input/xyz_only_Laser_map_5.pcd
Height map creation and extraction took: 1.990083ms
Extracted points count: 15958
Successfully saved extracted points to data/output/extracted_person_cluster.pcd
Height map data written to data/output/height_map-0_5.json
```

```bash
Finished `release` profile [optimized] target(s) in 0.02s
    Running `target/release/pcd-vulkano`
Loaded 66353 points from data/input/edit-h927-mid360.pcd
Height map creation and extraction took: 1.152541ms
Extracted points count: 12171
Successfully saved extracted points to data/output/extracted_person_cluster.pcd
Height map data written to data/output/height_map-0_1.json
```

## Jetson agx orin (max power)
```bash
    Finished `release` profile [optimized] target(s) in 0.03s
     Running `target/release/pcd-vulkano`
Loaded 53257 points from data/input/xyz_only_Laser_map_5.pcd
Height map creation and extraction took: 3.706992ms
Extracted points count: 15958
Successfully saved extracted points to data/output/extracted_person_cluster.pcd
Height map data written to data/output/height_map-0_5.json
```

```bash
Loaded 16506 points from data/input/output.pcd
Height map creation and extraction took: 2.895738ms
Extracted points count: 2480
Successfully saved extracted points to data/output/extracted_person_cluster.pcd
Height map data written to data/output/height_map-0_5.json
root@ubuntu:~/remove-background-pcd# cargo run --release
```
# References
https://claude.ai/chat/4885b53d-f637-4618-ba1c-30f99537a7bd

# Log